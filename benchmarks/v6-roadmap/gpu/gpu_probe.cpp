// Local Windows research probe. No file inputs, no archive support.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <algorithm>
#include <array>
#include <chrono>
#include <cstdint>
#include <cstring>
#include <iomanip>
#include <iostream>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

#pragma comment(lib, "d3d11.lib")
#pragma comment(lib, "dxgi.lib")
#pragma comment(lib, "d3dcompiler.lib")

using Microsoft::WRL::ComPtr;
using Word = std::uint32_t;
using Words = std::vector<Word>;
using Clock = std::chrono::steady_clock;
constexpr UINT pageWords = 1024, pages = 4096, maskWords = pages / 32;
constexpr UINT chunkWords = pages * pageWords, summaryWords = maskWords + 1;
constexpr UINT chunkBytes = chunkWords * 4;
constexpr Word sparseMagic = 0x31504751; // QGP1
constexpr Word storeMagic = 0x31524751; // QGR1
constexpr size_t headerWords = 2;
static_assert(sizeof(Word) == 4 && chunkBytes == 16 * 1024 * 1024);

static double elapsed(Clock::time_point start) {
    return std::chrono::duration<double, std::milli>(Clock::now() - start).count();
}

struct DeviceError : std::runtime_error { using std::runtime_error::runtime_error; };
static void check(HRESULT hr, const char* op) {
    if (FAILED(hr)) {
        std::ostringstream reason;
        reason << op << " failed (0x" << std::hex << static_cast<unsigned long>(hr) << ')';
        throw DeviceError(reason.str());
    }
}

class Gpu {
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11Buffer> input, flags, offsets, summary, packed, readSummary, readPacked;
    ComPtr<ID3D11ShaderResourceView> srv;
    std::array<ComPtr<ID3D11UnorderedAccessView>, 4> views;
    ComPtr<ID3D11ComputeShader> classify, prefix, compact;

    ComPtr<ID3D11Buffer> buffer(UINT words, UINT bind) {
        D3D11_BUFFER_DESC d{};
        d.ByteWidth = words * 4;
        d.BindFlags = bind;
        d.Usage = bind ? D3D11_USAGE_DEFAULT : D3D11_USAGE_STAGING;
        d.CPUAccessFlags = bind ? 0 : D3D11_CPU_ACCESS_READ;
        ComPtr<ID3D11Buffer> result;
        check(device->CreateBuffer(&d, nullptr, &result), "CreateBuffer");
        return result;
    }

    void uav(size_t slot, ComPtr<ID3D11Buffer>& out, UINT count) {
        out = buffer(count, D3D11_BIND_UNORDERED_ACCESS);
        D3D11_UNORDERED_ACCESS_VIEW_DESC d{};
        d.Format = DXGI_FORMAT_R32_UINT;
        d.ViewDimension = D3D11_UAV_DIMENSION_BUFFER;
        d.Buffer.NumElements = count;
        check(device->CreateUnorderedAccessView(out.Get(), &d, &views[slot]), "CreateUAV");
    }

    void shader(const char* entry, ComPtr<ID3D11ComputeShader>& out) {
        ComPtr<ID3DBlob> code, errors;
        HRESULT hr = D3DCompileFromFile(L"compact.hlsl", nullptr, nullptr, entry, "cs_5_0",
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &code, &errors);
        // A missing or broken source is a test failure, not a slow-GPU fallback.
        if (FAILED(hr)) {
            if (errors) std::cerr << static_cast<const char*>(errors->GetBufferPointer());
            throw std::runtime_error(std::string("Shader compilation failed: ") + entry);
        }
        check(device->CreateComputeShader(code->GetBufferPointer(), code->GetBufferSize(),
              nullptr, &out), "CreateComputeShader");
    }

    void dispatch(ID3D11ComputeShader* cs, UINT count) {
        context->CSSetShader(cs, nullptr, 0);
        context->Dispatch(count, 1, 1);
    }

    void readback(ID3D11Buffer* staging, Word* output, UINT bytes) {
        D3D11_MAPPED_SUBRESOURCE m{};
        check(context->Map(staging, 0, D3D11_MAP_READ, 0, &m), "Readback");
        std::memcpy(output, m.pData, bytes);
        context->Unmap(staging, 0);
    }

public:
    std::string name;
    Gpu() {
        ComPtr<IDXGIFactory6> factory;
        check(CreateDXGIFactory1(IID_PPV_ARGS(&factory)), "DXGI factory");
        ComPtr<IDXGIAdapter1> adapter;
        DXGI_ADAPTER_DESC1 desc{};
        for (UINT i = 0; ; ++i) {
            adapter.Reset();
            check(factory->EnumAdapterByGpuPreference(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                  IID_PPV_ARGS(&adapter)), "Hardware adapter selection");
            check(adapter->GetDesc1(&desc), "Adapter description");
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE) continue;
            const D3D_FEATURE_LEVEL level = D3D_FEATURE_LEVEL_11_0;
            if (SUCCEEDED(D3D11CreateDevice(adapter.Get(), D3D_DRIVER_TYPE_UNKNOWN, nullptr,
                         0, &level, 1, D3D11_SDK_VERSION, &device, nullptr, &context))) break;
        }
        for (wchar_t c : desc.Description) {
            if (!c) break;
            name += c < 128 ? static_cast<char>(c) : '?';
        }
        shader("classify", classify);
        shader("prefix", prefix);
        shader("compact", compact);
        input = buffer(chunkWords, D3D11_BIND_SHADER_RESOURCE);
        D3D11_SHADER_RESOURCE_VIEW_DESC src{};
        src.ViewDimension = D3D11_SRV_DIMENSION_BUFFER;
        src.Format = DXGI_FORMAT_R32_UINT;
        src.Buffer.NumElements = chunkWords;
        check(device->CreateShaderResourceView(input.Get(), &src, &srv), "CreateSRV");
        uav(0, flags, pages);
        uav(1, offsets, pages);
        uav(2, summary, summaryWords);
        uav(3, packed, chunkWords);
        readSummary = buffer(summaryWords, 0);
        readPacked = buffer(chunkWords, 0);
    }

    size_t encodeChunk(const Word* source, Word* output) {
        context->UpdateSubresource(input.Get(), 0, nullptr, source, 0, 0);
        ID3D11UnorderedAccessView* resources[] = {
            views[0].Get(), views[1].Get(), views[2].Get(), views[3].Get()
        };
        context->CSSetShaderResources(0, 1, srv.GetAddressOf());
        context->CSSetUnorderedAccessViews(0, 4, resources, nullptr);
        dispatch(classify.Get(), pages);
        dispatch(prefix.Get(), 1);
        dispatch(compact.Get(), pages);
        ID3D11ShaderResourceView* noSource = nullptr;
        ID3D11UnorderedAccessView* noOutputs[4]{};
        context->CSSetShaderResources(0, 1, &noSource);
        context->CSSetUnorderedAccessViews(0, 4, noOutputs, nullptr);

        Word meta[summaryWords];
        context->CopyResource(readSummary.Get(), summary.Get());
        readback(readSummary.Get(), meta, sizeof(meta));
        if (meta[0] > pages) throw std::runtime_error("GPU returned an invalid page count");
        std::memcpy(output, meta + 1, maskWords * 4);
        if (meta[0]) {
            const UINT bytes = meta[0] * pageWords * 4;
            D3D11_BOX range{0, 0, 0, bytes, 1, 1};
            context->CopySubresourceRegion(readPacked.Get(), 0, 0, 0, 0, packed.Get(), 0, &range);
            readback(readPacked.Get(), output + maskWords, bytes);
        }
        return maskWords + static_cast<size_t>(meta[0]) * pageWords;
    }
};

static bool blank(const Word* page) {
    static constexpr Word zero[pageWords]{};
    return page[0] == 0 && std::memcmp(page, zero, sizeof(zero)) == 0;
}

static size_t cpuChunk(const Word* source, Word* output) {
    std::fill_n(output, maskWords, 0u);
    size_t used = maskWords;
    UINT start = 0;
    // Coalesce consecutive occupied pages for the CPU copy path.
    for (UINT p = 0; p <= pages; ++p) {
        if (p != pages && !blank(source + p * pageWords)) {
            output[p / 32] |= 1u << (p % 32);
        } else {
            const size_t words = (p - start) * pageWords;
            if (words) std::memcpy(output + used, source + start * pageWords, words * 4);
            used += words;
            start = p + 1;
        }
    }
    return used;
}

enum class Path { Cpu, Gpu, Store };
static const char* label(Path path) {
    return path == Path::Gpu ? "gpu" : path == Path::Cpu ? "cpu" : "store";
}

static size_t encode(const Words& input, Words& out, Path path, Gpu* device) {
    out[0] = path == Path::Store ? storeMagic : sparseMagic;
    out[1] = static_cast<Word>(input.size() * 4);
    if (path == Path::Store) {
        std::memcpy(out.data() + headerWords, input.data(), input.size() * 4);
        return input.size() + headerWords;
    }
    size_t pos = headerWords;
    for (size_t offset = 0; offset < input.size(); offset += chunkWords) {
        if (path == Path::Gpu)
            pos += device->encodeChunk(input.data() + offset, out.data() + pos);
        else
            pos += cpuChunk(input.data() + offset, out.data() + pos);
    }
    return pos;
}

// Decode into independent storage and compare every byte, outside the timer.
static void verify(const Words& src, const Words& frame, size_t used, Words& restored) {
    if (used < headerWords || used > frame.size() || frame[1] != src.size() * 4)
        throw std::runtime_error("Bad header");
    if (frame[0] == storeMagic) {
        if (used - headerWords != src.size()) throw std::runtime_error("Bad stored size");
        std::copy_n(frame.data() + headerWords, src.size(), restored.data());
    } else {
        if (frame[0] != sparseMagic) throw std::runtime_error("Bad signature");
        size_t pos = headerWords;
        for (size_t offset = 0; offset < src.size(); offset += chunkWords) {
            if (used - pos < maskWords) throw std::runtime_error("Missing bitmap");
            const Word* mask = frame.data() + pos;
            pos += maskWords;
            for (UINT p = 0; p < pages; ++p) {
                Word* page = restored.data() + offset + p * pageWords;
                if (mask[p / 32] & (1u << (p % 32))) {
                    if (used - pos < pageWords) throw std::runtime_error("Missing page");
                    std::copy_n(frame.data() + pos, pageWords, page);
                    pos += pageWords;
                } else {
                    std::fill_n(page, pageWords, 0u);
                }
            }
        }
        if (pos != used) throw std::runtime_error("Unexpected payload");
    }
    if (restored != src) throw std::runtime_error("Round trip mismatch");
}

static std::uint64_t next(std::uint64_t& s) {
    std::uint64_t x = (s += 0x9e3779b97f4a7c15ULL);
    x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9ULL;
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebULL;
    return x ^ (x >> 31);
}

static void generate(Words& data, unsigned zeroPct, std::uint64_t seed) {
    for (size_t base = 0; base < data.size(); base += pageWords) {
        if (next(seed) % 100 < zeroPct) {
            std::fill_n(data.data() + base, pageWords, 0u);
        } else if (next(seed) % 16 == 0) {
            // Force a scan through the last word to disprove "all zero".
            std::fill_n(data.data() + base, pageWords, 0u);
            data[base + pageWords - 1] = 1;
        } else {
            for (UINT offset = 0; offset < pageWords; ++offset)
                data[base + offset] = static_cast<Word>(next(seed));
        }
    }
}

struct Policy {
    bool gpuMixed = false;
    bool gpuSparse = false;
    Path choose(const Words& source, bool available) const {
        constexpr size_t samples = 256;
        const size_t total = source.size() / pageWords;
        size_t empty = 0;
        std::uint64_t seed = 20261215;
        for (size_t i = 0; i < samples; ++i) {
            const size_t page = i * total / samples + next(seed) % (total / samples);
            if (blank(source.data() + page * pageWords)) ++empty;
        }
        if (!empty) return Path::Store;
        const bool wins = empty * 4 >= samples * 3 ? gpuSparse : gpuMixed;
        return available && wins ? Path::Gpu : Path::Cpu;
    }
};

struct Report {
    std::string phase, dataset, requested;
    int round;
    Path route;
    size_t bytes, packed;
    double ms;
    void print() const {
        std::cout << phase << ',' << dataset << ',' << requested << ',' << round << ','
                  << label(route) << ',' << bytes << ',' << packed << ','
                  << std::fixed << std::setprecision(5) << ms << ",yes\n";
    }
};

class Fixture {
    Words input, output, reference, restored;
    size_t cpuSize = 0;

public:
    Fixture(UINT chunks, unsigned zeroPct, std::uint64_t seed)
        : input(static_cast<size_t>(chunks) * chunkWords),
          output(input.size() + headerWords + chunks * maskWords),
          reference(output.size()), restored(input.size()) {
        generate(input, zeroPct, seed);
    }
    // Cold GPU setup is measured separately and added to the first encode.
    double run(const char* phase, const char* dataset, const char* request,
               int round, const Policy& policy, std::unique_ptr<Gpu>& device,
               double initMs = 0) {
        const auto start = Clock::now();
        Path route = request[0] == 'a' ? policy.choose(input, !!device)
                   : request[0] == 'g' ? Path::Gpu : Path::Cpu;
        if (route == Path::Gpu && !device) throw std::runtime_error("Device unavailable");
        size_t count;
        try {
            count = encode(input, output, route, device.get());
        } catch (const DeviceError& error) {
            std::cerr << error.what() << ". Falling back to CPU.\n";
            device.reset();
            route = Path::Cpu;
            count = encode(input, output, route, nullptr);
        }
        const double time = elapsed(start) + initMs;
        verify(input, output, count, restored);
        if (!cpuSize) {
            if (route != Path::Cpu) throw std::runtime_error("Missing CPU reference");
            std::copy_n(output.data(), count, reference.data());
            cpuSize = count;
        }
        if (route != Path::Store && (count != cpuSize ||
                std::memcmp(reference.data(), output.data(), count * 4)))
            throw std::runtime_error("Noncanonical sparse stream");
        Report{phase,dataset,request,round,route,input.size()*4,count*4,time}.print();
        return time;
    }
};

static double median(std::vector<double> samples) {
    std::sort(samples.begin(), samples.end());
    return samples[samples.size() / 2];
}

// Calibration has separate seeds and a separate cost. Auto uses a substantial
// margin to avoid sending host data to an accelerator on near ties.
static bool calibrate(unsigned zeroPct, const char* name, std::unique_ptr<Gpu>& gpu) {
    if (!gpu) return false;
    Fixture probe(1,zeroPct,0xe35ae6a4ULL + zeroPct);
    std::vector<double> cpu, hardware;
    for (int i=0; i<3; ++i) {
        for (int j=0; j<2; ++j) {
            const bool onGpu = (i+j)%2 != 0;
            const double ms = probe.run("calibration",name,onGpu?"gpu":"cpu",i+1,{},gpu);
            if (!gpu) return false;
            (onGpu?hardware:cpu).push_back(ms);
        }
    }
    return median(hardware) < 0.9*median(cpu);
}

int main(int argc, char** argv) try {
    const unsigned long mib = argc > 1 ? std::stoul(argv[1]) : 128;
    const int rounds = argc > 2 ? std::stoi(argv[2]) : 5;
    const bool noGpu = argc == 4 && std::string(argv[3]) == "--cpu-only";
    if (mib < 16 || mib > 512 || mib % 16 || rounds < 3 || rounds > 15 || !(rounds%2)
        || argc > 4 || (argc == 4 && !noGpu))
        throw std::runtime_error("Usage: gpu_probe [MiB: 16..512 step 16] [odd rounds: 3..15] [--cpu-only]");
    std::cout << "phase,workload,requested,round,route,raw_bytes,packed_bytes,elapsed_ms,verified\n";
    std::unique_ptr<Gpu> gpu;
    Policy policy;
    struct Case { const char* name; unsigned empty; };
    const Case cases[] = {{"sparse",90},{"mixed",50},{"dense",0},{"all_zero",100}};
    for (const auto& item : cases) {
        Fixture data(static_cast<UINT>(mib/16),item.empty,0x1ca3f1960ULL + item.empty);
        const bool first = &item == cases;
        data.run(first ? "first" : "warmup",item.name,"cpu",0,policy,gpu);
        if (first && !noGpu) {
            const auto start = Clock::now();
            try {
                gpu = std::make_unique<Gpu>();
            } catch (const DeviceError& e) {
                std::cerr << e.what() << ". GPU unavailable, using CPU.\n";
            }
            const double startup = elapsed(start);
            if (gpu) {
                std::cerr << "Adapter: " << gpu->name << ". Device + HLSL startup: " << startup << " ms\n";
                data.run("first",item.name,"gpu",0,policy,gpu,startup);
                const auto begin = Clock::now();
                policy.gpuMixed = calibrate(50,"mixed",gpu);
                policy.gpuSparse = calibrate(90,"sparse",gpu);
                std::cerr << "Calibration wall time including checks: " << elapsed(begin) << " ms\n";
                std::cerr << "GPU eligible for mixed: " << policy.gpuMixed
                          << ", sparse: " << policy.gpuSparse << '\n';
            }
        } else if (gpu) {
            data.run("warmup",item.name,"gpu",0,policy,gpu);
        }
        data.run("warmup",item.name,"auto",0,policy,gpu);
        const char* names[] = {"cpu","gpu","auto"};
        for (int i = 0; i < rounds; ++i) {
            for (int j = 0; j < 3; ++j) {
                const char* mode = names[(i+j)%3];
                if (!gpu && mode[0] == 'g') continue;
                data.run("warm",item.name,mode,i+1,policy,gpu);
            }
        }
    }
    return 0;
} catch (const std::exception& e) {
    std::cerr << e.what() << '\n';
    return 1;
}
