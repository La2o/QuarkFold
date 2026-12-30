// Smoke-test the in-process server directly, without registration or invocation.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <shlobj.h>
#include <wrl/client.h>

#include <cstdio>
#include <cstring>
#include <filesystem>
#include <memory>
#include <stdexcept>
#include <string>

#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "shell32.lib")

namespace {
using Microsoft::WRL::ComPtr;
using GetClassObject = HRESULT(STDAPICALLTYPE*)(REFCLSID, REFIID, void**);
constexpr CLSID commandId = {
    0x5669fd86, 0xadc2, 0x4624, {0xa4, 0x70, 0x74, 0x75, 0x09, 0x24, 0xa2, 0x1d}};

void require(bool condition, const char* message) {
    if (!condition) throw std::runtime_error(message);
}

void check(HRESULT result, const char* operation) {
    if (result != S_OK) {
        std::fprintf(stderr, "HRESULT 0x%08lX at ", static_cast<unsigned long>(result));
        throw std::runtime_error(operation);
    }
}

struct TaskFree {
    void operator()(void* ptr) const noexcept { CoTaskMemFree(ptr); }
};

struct PidlFree {
    using pointer = PIDLIST_ABSOLUTE;
    void operator()(pointer ptr) const noexcept { ILFree(ptr); }
};

auto parseItem(const wchar_t* path, bool folder) {
    const auto absolute = std::filesystem::absolute(path);
    const DWORD attrs = GetFileAttributesW(absolute.c_str());
    require(attrs != INVALID_FILE_ATTRIBUTES &&
                ((attrs & FILE_ATTRIBUTE_DIRECTORY) != 0) == folder,
            "Missing fixture or wrong fixture type");
    PIDLIST_ABSOLUTE pidl = nullptr;
    check(SHParseDisplayName(absolute.c_str(), nullptr, &pidl, 0, nullptr),
          "SHParseDisplayName");
    return std::unique_ptr<ITEMIDLIST_ABSOLUTE, PidlFree>(pidl);
}

std::wstring title(IExplorerCommand* command, IShellItemArray* items) {
    PWSTR value = nullptr;
    check(command->GetTitle(items, &value), "GetTitle");
    std::unique_ptr<wchar_t, TaskFree> text(value);
    require(value != nullptr, "Null command title");
    return std::wstring(value);
}

bool enabled(IExplorerCommand* command, IShellItemArray* items) {
    EXPCMDSTATE state = ECS_DISABLED;
    check(command->GetState(items, TRUE, &state), "GetState");
    return (state & (ECS_DISABLED | ECS_HIDDEN)) == 0;
}

void testSelection(IExplorerCommand* root, const char* label, bool canExtract,
                   PCIDLIST_ABSOLUTE first, PCIDLIST_ABSOLUTE second = nullptr) {
    std::printf("Checking %s\n", label);
    PCIDLIST_ABSOLUTE paths[] = {first, second};
    const UINT count = second ? 2u : 1u;
    ComPtr<IShellItemArray> items;
    check(SHCreateShellItemArrayFromIDLists(count, paths, items.GetAddressOf()),
          "SHCreateShellItemArrayFromIDLists");
    DWORD actual = 0;
    check(items->GetCount(&actual), "GetCount");
    require(actual == count, "Selection count mismatch");
    require(title(root, items.Get()).rfind(L"QuarkFold", 0) == 0, "Wrong parent title");
    require(enabled(root, items.Get()), "Parent command unavailable");
    EXPCMDFLAGS flags = 0;
    check(root->GetFlags(&flags), "GetFlags");
    require((flags & ECF_HASSUBCOMMANDS) != 0, "Missing ECF_HASSUBCOMMANDS");

    ComPtr<IEnumExplorerCommand> commands;
    check(root->EnumSubCommands(commands.GetAddressOf()), "EnumSubCommands");
    require(commands.Get() != nullptr, "Missing command enumerator");
    bool create = false, extract = false, here = false;
    for (unsigned index = 0;; ++index) {
        require(index < 64, "Command enumeration did not terminate");
        ComPtr<IExplorerCommand> child;
        ULONG fetched = 0;
        const HRESULT result = commands->Next(1, child.GetAddressOf(), &fetched);
        if (result == S_FALSE) {
            require(fetched == 0 && child.Get() == nullptr, "Invalid enumeration end");
            break;
        }
        check(result, "IEnumExplorerCommand::Next");
        require(fetched == 1 && child.Get() != nullptr, "Missing child command");
        // Windows remembers a command by this name, so it must never change.
        GUID expected = commandId, id{};
        expected.Data1 += index + 1;
        check(child->GetCanonicalName(&id), "GetCanonicalName");
        require(id == expected, "Changed command identity");
        const auto name = title(child.Get(), items.Get());
        if (name.rfind(L"Create archive", 0) == 0) {
            require(!create && index == 0, "Duplicate or moved Create command");
            require(enabled(child.Get(), items.Get()), "Create command unavailable");
            create = true;
        } else if (name.rfind(L"Extract archive", 0) == 0) {
            require(!extract && index == 1, "Duplicate or moved Extract command");
            require(enabled(child.Get(), items.Get()) == canExtract, "Wrong Extract state");
            extract = true;
        } else if (name == L"Extract here") {
            require(!here && index == 2, "Duplicate or moved Extract here command");
            require(enabled(child.Get(), items.Get()) == canExtract, "Wrong Extract here state");
            here = true;
        }
    }
    require(create && extract && here, "Expected Create, Extract and Extract here commands");
}

void run(HMODULE dll, wchar_t** args) {
    const auto proc = GetProcAddress(dll, "DllGetClassObject");
    require(proc != nullptr, "Missing DllGetClassObject export");
    GetClassObject getClassObject = nullptr;
    static_assert(sizeof(getClassObject) == sizeof(proc));
    std::memcpy(&getClassObject, &proc, sizeof(proc));
    ComPtr<IClassFactory> factory;
    check(getClassObject(commandId, IID_PPV_ARGS(factory.GetAddressOf())), "DllGetClassObject");
    require(factory.Get() != nullptr, "Missing class factory");
    ComPtr<IExplorerCommand> root;
    check(factory->CreateInstance(nullptr, IID_PPV_ARGS(root.GetAddressOf())), "CreateInstance");
    require(root.Get() != nullptr, "Missing root command");

    const auto file = parseItem(args[2], false);
    const auto folder = parseItem(args[3], true);
    const auto archive = parseItem(args[4], false);
    const auto zip = parseItem(args[5], false);
    testSelection(root.Get(), "one text file", false, file.get());
    testSelection(root.Get(), "text file and directory", false, file.get(), folder.get());
    testSelection(root.Get(), "one .qfold archive", true, archive.get());
    testSelection(root.Get(), "two archives", true, archive.get(), zip.get());
    testSelection(root.Get(), "archive and text file", false, archive.get(), file.get());
    testSelection(root.Get(), "archive and directory", false, zip.get(), folder.get());
}
} // namespace

int wmain(int argc, wchar_t** argv) {
    if (argc != 6) {
        std::fprintf(stderr, "Usage: test.exe extension.dll file.txt directory archive.qfold archive.zip\n");
        return 2;
    }
    const HRESULT init = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    if (FAILED(init)) {
        std::fprintf(stderr, "CoInitializeEx failed (0x%08lX)\n", static_cast<unsigned long>(init));
        return 1;
    }
    HMODULE dll = nullptr;
    int status = 0;
    try {
        dll = LoadLibraryExW(std::filesystem::absolute(argv[1]).c_str(), nullptr,
                             LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
        require(dll != nullptr, "Cannot load Explorer extension");
        run(dll, argv);
        std::puts("Explorer command smoke test passed");
    } catch (const std::exception& error) {
        std::fprintf(stderr, "FAILED: %s\n", error.what());
        status = 1;
    }
    if (dll) FreeLibrary(dll);
    CoUninitialize();
    return status;
}
