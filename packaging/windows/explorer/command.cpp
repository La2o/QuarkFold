// Explorer supplies the whole selection in a single call. The desktop app
// validates it before doing any work. Only Extract here starts without asking.
#define NOMINMAX
#include <windows.h>
#include <appmodel.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <wrl.h>
#include <string>
#include <string_view>
#include <memory>

#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "shlwapi.lib")
#pragma comment(lib, "uuid.lib")

using namespace Microsoft::WRL;
using Classic = RuntimeClassFlags<ClassicCom>;
extern "C" IMAGE_DOS_HEADER __ImageBase;

namespace {
// The number of an action is part of its identity. Add new ones at the end.
enum class Action { Menu, Create, Extract, ExtractHere };
constexpr ULONG childCount = 3;

HRESULT desktop(std::wstring& path) {
    path.resize(32768);
    DWORD n = GetModuleFileNameW(reinterpret_cast<HMODULE>(&__ImageBase),
                                 path.data(), static_cast<DWORD>(path.size()));
    if (!n || n >= path.size()) return HRESULT_FROM_WIN32(ERROR_BAD_PATHNAME);
    path.resize(n);
    auto slash = path.rfind(L'\\');
    if (slash == std::wstring::npos) return E_FAIL;
    path.resize(slash + 1);
    path += L"quarkfold-desktop.exe";
    return S_OK;
}

using ShellString = std::unique_ptr<wchar_t, decltype(&CoTaskMemFree)>;

HRESULT itemPath(IShellItemArray* items, DWORD index, ShellString& path, bool fileOnly) {
    ComPtr<IShellItem> item;
    HRESULT hr = items->GetItemAt(index, &item);
    if (FAILED(hr)) return hr;
    if (fileOnly) {
        SFGAOF attributes = 0;
        hr = item->GetAttributes(SFGAO_FOLDER | SFGAO_STREAM, &attributes);
        if (FAILED(hr)) return hr;
        // Explorer also treats ZIP files as browsable folders.
        if ((attributes & SFGAO_FOLDER) && !(attributes & SFGAO_STREAM)) return E_INVALIDARG;
    }
    PWSTR value = nullptr;
    hr = item->GetDisplayName(SIGDN_FILESYSPATH, &value);
    path.reset(value);
    if (FAILED(hr)) return hr;
    if (!value || !*value || wcschr(value, L'"') || value[wcslen(value)-1] == L'\\')
        return E_INVALIDARG;
    return S_OK;
}

bool archive(IShellItemArray* items, DWORD index) {
    ShellString path(nullptr, CoTaskMemFree);
    if (FAILED(itemPath(items, index, path, true))) return false;
    std::wstring_view name(path.get());
    for (auto ext : {L".qfold", L".qf", L".zip", L".7z", L".rar", L".tar",
                     L".tgz", L".txz", L".tbz2", L".tar.zst", L".tar.gz", L".tar.bz2",
                     L".tar.xz", L".tar.sz", L".tar.br", L".tar.lz4", L".cab",
                     L".tar.lz", L".tar.lzma", L".tlz", L".tzst", L".tar.zstd", L".tbz", L".tlz4", L".jar", L".war",
                     L".ear", L".apk", L".aab", L".epub", L".whl", L".nupkg", L".vsix",
                     L".xpi", L".kmz", L".cbz", L".cbr", L".cb7", L".cbt"}) {
        auto n = wcslen(ext);
        if (name.size() > n && _wcsicmp(path.get() + name.size() - n, ext) == 0) return true;
    }
    return false;
}

bool archives(IShellItemArray* items, DWORD count) {
    for (DWORD i = 0; i < count; ++i)
        if (!archive(items, i)) return false;
    return count > 0;
}

class Children;
} // namespace

class __declspec(uuid("5669FD86-ADC2-4624-A470-74750924A21D")) QuarkFoldCommand
    : public RuntimeClass<Classic, IExplorerCommand> {
    Action action;
public:
    explicit QuarkFoldCommand(Action which = Action::Menu) noexcept : action(which) {}
    bool extracts() const noexcept {
        return action == Action::Extract || action == Action::ExtractHere;
    }

    IFACEMETHODIMP GetTitle(IShellItemArray*, PWSTR* title) override {
        return SHStrDupW(action == Action::Menu ? L"QuarkFold" :
                         action == Action::Create ? L"Create archive..." :
                         action == Action::Extract ? L"Extract archive..." : L"Extract here", title);
    }
    IFACEMETHODIMP GetIcon(IShellItemArray*, PWSTR* icon) override try {
        *icon = nullptr;
        std::wstring exe;
        HRESULT hr = desktop(exe);
        if (FAILED(hr)) return hr;
        return SHStrDupW((L"\"" + exe + L"\",0").c_str(), icon);
    } catch (...) { return E_OUTOFMEMORY; }
    IFACEMETHODIMP GetToolTip(IShellItemArray*, PWSTR* tip) override {
        *tip = nullptr;
        return E_NOTIMPL;
    }
    IFACEMETHODIMP GetCanonicalName(GUID* name) override {
        *name = __uuidof(QuarkFoldCommand);
        name->Data1 += static_cast<ULONG>(action);
        return S_OK;
    }
    IFACEMETHODIMP GetState(IShellItemArray* items, BOOL, EXPCMDSTATE* state) override {
        DWORD count = 0;
        *state = ECS_HIDDEN;
        if (items && SUCCEEDED(items->GetCount(&count)) && count &&
            (!extracts() || archives(items, count))) *state = ECS_ENABLED;
        return S_OK;
    }
    IFACEMETHODIMP GetFlags(EXPCMDFLAGS* flags) override {
        *flags = action == Action::Menu ? ECF_HASSUBCOMMANDS : ECF_DEFAULT;
        return S_OK;
    }
    IFACEMETHODIMP EnumSubCommands(IEnumExplorerCommand** commands) override;
    IFACEMETHODIMP Invoke(IShellItemArray* items, IBindCtx*) override try {
        if (action == Action::Menu) return E_NOTIMPL;
        DWORD count = 0;
        if (!items || FAILED(items->GetCount(&count)) || !count) return E_INVALIDARG;
        if (extracts() && !archives(items, count)) return E_INVALIDARG;
        std::wstring exe;
        HRESULT hr = desktop(exe);
        if (FAILED(hr)) return hr;
        std::wstring args = L"\"" + exe + (action == Action::Create ? L"\" --create" :
                                          action == Action::Extract ? L"\" --extract" : L"\" --extract-here");
        for (DWORD i = 0; i < count; ++i) {
            ShellString path(nullptr, CoTaskMemFree);
            hr = itemPath(items, i, path, false);
            if (FAILED(hr)) return hr;
            args += L" \"";
            args += path.get();
            args += L'"';
            if (args.size() >= 32767) {
                MessageBoxW(nullptr, L"This selection is too long for Windows. Select the items inside QuarkFold instead.",
                            L"QuarkFold", MB_OK | MB_ICONINFORMATION);
                return HRESULT_FROM_WIN32(ERROR_FILENAME_EXCED_RANGE);
            }
        }
        STARTUPINFOW si{};
        si.cb = sizeof(si);
        PROCESS_INFORMATION pi{};
        const auto folder = exe.substr(0, exe.rfind(L'\\'));
        if (!CreateProcessW(exe.c_str(), args.data(), nullptr, nullptr, FALSE, 0, nullptr,
                            folder.c_str(), &si, &pi)) return HRESULT_FROM_WIN32(GetLastError());
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
        return S_OK;
    } catch (...) { return E_OUTOFMEMORY; }
};

namespace {
class Children final : public RuntimeClass<Classic, IEnumExplorerCommand> {
    ULONG cursor;
public:
    explicit Children(ULONG start = 0) noexcept : cursor(start) {}
    IFACEMETHODIMP Next(ULONG count, IExplorerCommand** out, ULONG* fetched) override {
        if (fetched) *fetched = 0;
        if (!out || (!fetched && count != 1)) return E_POINTER;
        ULONG n = 0;
        while (n < count && cursor < childCount) {
            auto child = Make<QuarkFoldCommand>(static_cast<Action>(cursor + 1));
            if (!child) {
                while (n) out[--n]->Release();
                return E_OUTOFMEMORY;
            }
            out[n++] = child.Detach();
            ++cursor;
        }
        if (fetched) *fetched = n;
        return n == count ? S_OK : S_FALSE;
    }
    IFACEMETHODIMP Skip(ULONG count) override {
        if (count > childCount - cursor) { cursor = childCount; return S_FALSE; }
        cursor += count;
        return S_OK;
    }
    IFACEMETHODIMP Reset() override { cursor = 0; return S_OK; }
    IFACEMETHODIMP Clone(IEnumExplorerCommand** copy) override {
        *copy = Make<Children>(cursor).Detach();
        return *copy ? S_OK : E_OUTOFMEMORY;
    }
};
}

HRESULT QuarkFoldCommand::EnumSubCommands(IEnumExplorerCommand** commands) {
    *commands = nullptr;
    if (action != Action::Menu) return E_NOTIMPL;
    *commands = Make<Children>().Detach();
    return *commands ? S_OK : E_OUTOFMEMORY;
}

// Packaged commands appear in both menus. Hide the per-user fallback while
// the native package is registered and restore it automatically on removal.
#ifndef QF_MENU_FAMILY
#define QF_MENU_FAMILY La2o.QuarkFold.ExplorerPreview_s5jzf6qwcf2dg
#endif
#define QF_LITERAL_IMPL(value) #value
#define QF_LITERAL(value) QF_LITERAL_IMPL(value)
class __declspec(uuid("E95527F5-874E-424F-8206-DA86763E6888")) ClassicCommand final
    : public QuarkFoldCommand {
public:
    IFACEMETHODIMP GetState(IShellItemArray* items, BOOL slow, EXPCMDSTATE* state) override {
        UINT32 count = 0, length = 0;
        const LONG result = GetPackagesByPackageFamily(
            L"" QF_LITERAL(QF_MENU_FAMILY), &count, nullptr, &length, nullptr);
        if ((result == ERROR_INSUFFICIENT_BUFFER || result == ERROR_SUCCESS) && count) {
            *state = ECS_HIDDEN;
            return S_OK;
        }
        return QuarkFoldCommand::GetState(items, slow, state);
    }
};

CoCreatableClass(ClassicCommand);
CoCreatableClass(QuarkFoldCommand);
STDAPI DllGetClassObject(REFCLSID clsid, REFIID iid, void** result) {
    return Module<InProc>::GetModule().GetClassObject(clsid, iid, result);
}
STDAPI DllCanUnloadNow() {
    return Module<InProc>::GetModule().Terminate() ? S_OK : S_FALSE;
}
