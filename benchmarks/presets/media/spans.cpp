// Read one stream, at most 128 MiB. Research probe only. No archive parser.
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <iostream>
#include <unordered_map>
#include <vector>

using Bytes = std::vector<unsigned char>;
using Hash = std::uint64_t;

struct Anchor {
    std::size_t representative;
    int last_any = -9;
    int last_aligned = -9;
};

// Only store hashes of aligned target windows. An equal source may start at
// ANY byte in the previous eight frames. Check all hits against actual bytes.
void measure(const Bytes &data, std::size_t frame, std::size_t minimum,
             std::size_t step, std::size_t span) {
    constexpr Hash base = 257;
    Hash power = 1;
    for (std::size_t i = 0; i < span; ++i) power *= base;
    std::unordered_multimap<Hash, Anchor> index;
    Bytes filter(1 << 23);
    auto find_exact = [&](Hash h, std::size_t at) -> Anchor * {
        auto range = index.equal_range(h);
        for (auto it = range.first; it != range.second; ++it) {
            Anchor &entry = it->second;
            if (!std::memcmp(&data[at], &data[entry.representative], span)) return &entry;
        }
        return nullptr;
    };
    // The aligned grid resets at a frame boundary. References survive rehash.
    std::vector<Anchor *> targets;
    for (std::size_t lo = 0; lo < data.size(); lo += frame) {
        std::size_t end = std::min(data.size(), lo + frame);
        for (std::size_t at = lo; at + span <= end; at += step) {
            Hash h = 0;
            for (std::size_t i = at; i < at + span; ++i) h = h * base + data[i];
            filter[h >> 41] = 1;
            auto *a = find_exact(h, at);
            if (!a) a = &index.emplace(h, Anchor{at})->second;
            targets.push_back(a);
        }
    }
    std::size_t next = 0, aligned = 0, any = 0, covered = 0;
    for (std::size_t lo = 0; lo < data.size(); lo += frame) {
        int current = static_cast<int>(lo / frame);
        std::size_t end = std::min(data.size(), lo + frame), right = lo;
        for (std::size_t at = lo; at + span <= end; at += step) {
            Anchor &entry = *targets[next++];
            if (end - lo < minimum || current - entry.last_any > 8) continue;
            if (current - entry.last_aligned <= 8) ++aligned;
            ++any;
            // A match of minimum bytes contains a whole grid anchor when
            // span <= minimum - (step-1). This union also covers its edges.
            const auto margin = step == span ? 0 : step - 1;
            auto start = at - std::min(at - lo, margin);
            auto stop = std::min(end, at + span + margin);
            if (stop > right) covered += stop - std::max(start, right);
            right = stop;
        }
        // Advance the source index only after querying all targets in this
        // frame. A permitted source must not straddle a frame boundary.
        Hash h = 0;
        for (std::size_t i = lo; i < end; ++i) {
            h = h * base + data[i];
            if (i >= lo + span) h -= power * data[i - span];
            if (i + 1 < lo + span || !filter[h >> 41]) continue;
            const auto at = i + 1 - span;
            if (auto *entry = find_exact(h, at)) {
                entry->last_any = current;
                if ((at - lo) % step == 0) entry->last_aligned = current;
            }
        }
    }
    std::cout << (frame >> 20) << ',' << minimum << ',' << step << ',' << span
              << ',' << aligned << ',' << any << ',' << covered << '\n';
}

int main() {
    Bytes data(128u << 20);
    std::cin.read(reinterpret_cast<char *>(data.data()), data.size());
    data.resize(static_cast<std::size_t>(std::cin.gcount()));
    if (data.empty() || std::cin.bad() || std::cin.peek() != EOF) return 1;
    for (std::size_t frame : {2u << 20, 4u << 20}) {
        measure(data, frame, 4096, 4096, 4096);  // aligned controls
        measure(data, frame, 4096, 256, 3841);   // current size floor
        measure(data, frame, 1024, 256, 769);    // sensitivity controls
        measure(data, frame, 256, 128, 129);
    }
}
