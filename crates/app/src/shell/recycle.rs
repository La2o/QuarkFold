//! Move one file to the Recycle Bin, or leave it if Windows would delete it.
use std::{
    cell::Cell,
    fs::File,
    io::{Error, ErrorKind},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
    rc::Rc,
};
use windows::Win32::{
    Foundation::{E_ABORT, ERROR_SHARING_VIOLATION, HANDLE},
    Storage::FileSystem::*,
    UI::Shell::*,
};
use windows_core::{HRESULT, HSTRING, PCWSTR, Ref, Result, implement};

/// The kind of drive that holds this file, also if the drive has no letter of
/// its own.
pub(crate) fn drive_type(path: &Path) -> u32 {
    let mut root = [0; 1024];
    // SAFETY: Windows writes a NUL-terminated path into the buffer or fails.
    unsafe {
        match GetVolumePathNameW(&HSTRING::from(path), &mut root) {
            Ok(()) => GetDriveTypeW(PCWSTR(root.as_ptr())),
            Err(_) => 0,
        }
    }
}

/// Whether the file stays if this name is removed. Not if Windows cannot tell.
pub(crate) fn has_another_name(file: &Path) -> bool {
    // Without access to its data, a file that is in use can be opened too.
    let Ok(file) = File::options().access_mode(0).open(file) else {
        return false;
    };
    let mut about = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle is open during the call, and Windows fills the structure.
    let known = unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut about) };
    known.is_ok() && about.nNumberOfLinks > 1
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Seen {
    #[default]
    Nothing,
    Refused,
    InBin,
    Failed(HRESULT),
}

/// Hears from Windows what it is about to do, and what it did.
#[implement(IFileOperationProgressSink)]
struct Listener(Rc<Cell<Seen>>);

impl IFileOperationProgressSink_Impl for Listener_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 {
            return Ok(());
        }
        self.0.set(Seen::Refused);
        Err(E_ABORT.into())
    }

    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        result: HRESULT,
        in_bin: Ref<IShellItem>,
    ) -> Result<()> {
        // Without an item in the bin, the file was deleted for good.
        if self.0.get() != Seen::Refused {
            self.0.set(match (result.is_ok(), in_bin.is_some()) {
                (true, true) => Seen::InBin,
                (true, false) => Seen::Refused,
                (false, _) => Seen::Failed(result),
            });
        }
        Ok(())
    }

    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

/// `Unsupported` if Windows would delete the file for good.
fn reason(code: HRESULT) -> Error {
    match code {
        COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => {
            Error::from_raw_os_error(ERROR_SHARING_VIOLATION.0 as i32)
        }
        COPYENGINE_E_ACCESS_DENIED_SRC
        | COPYENGINE_E_ACCESS_DENIED_DEST
        | COPYENGINE_E_ACCESSDENIED_READONLY => ErrorKind::PermissionDenied.into(),
        COPYENGINE_E_RECYCLE_UNKNOWN_ERROR
        | COPYENGINE_E_RECYCLE_FORCE_NUKE
        | COPYENGINE_E_RECYCLE_SIZE_TOO_BIG
        | COPYENGINE_E_RECYCLE_PATH_TOO_LONG
        | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND => ErrorKind::Unsupported.into(),
        // An error of the system keeps its number.
        HRESULT(code) if code as u32 >> 16 == 0x8007 => Error::from_raw_os_error(code & 0xffff),
        code => Error::other(format!("{} (0x{:08X})", code.message(), code.0)),
    }
}

/// Call this on a thread of its own. Windows can still delete a file that is too
/// large for the bin after the listener has agreed, so the caller has to hold the
/// file by a second name. Tests cannot move anything: this is not part of them.
#[cfg(not(test))]
pub(crate) fn to_bin(path: &Path) -> std::io::Result<()> {
    use windows::Win32::System::Com::*;

    fn run(path: &Path, listener: &IFileOperationProgressSink) -> Result<()> {
        // No window: nobody could tell which program asks. Files that Windows
        // connects with this one, such as the folder of a web page, stay.
        let flags = FOF_NO_UI
            | FOF_ALLOWUNDO
            | FOF_NO_CONNECTED_ELEMENTS
            | FOFX_EARLYFAILURE
            | FOFX_RECYCLEONDELETE;
        // SAFETY: COM is ready on this thread, and every object is used and
        // released on it.
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
            let operation: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            operation.SetOperationFlags(flags)?;
            operation.DeleteItem(&item, listener)?;
            operation.PerformOperations()
        }
    }

    // SAFETY: a thread of its own has no other apartment. It is closed after the
    // last object of `run` is gone.
    let ready = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if ready.is_err() {
        return Err(reason(ready));
    }
    let seen = Rc::new(Cell::default());
    let result = run(path, &Listener(seen.clone()).into());
    // SAFETY: this belongs to the successful call above.
    unsafe { CoUninitialize() };
    match (seen.get(), result) {
        (Seen::InBin, _) => Ok(()),
        (Seen::Refused, _) => Err(ErrorKind::Unsupported.into()),
        (Seen::Failed(code), _) => Err(reason(code)),
        (Seen::Nothing, Err(error)) => Err(reason(error.code())),
        (Seen::Nothing, Ok(())) => Err(Error::other("Windows did not move it.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;

    fn listener() -> (Rc<Cell<Seen>>, IFileOperationProgressSink) {
        let seen = Rc::new(Cell::default());
        (seen.clone(), Listener(seen).into())
    }

    #[test]
    fn windows_may_only_go_on_if_the_file_goes_to_the_bin() {
        let bin = TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32;
        let other = (TSF_ALLOW_DECRYPTION.0 | TSF_USE_FULL_ACCESS.0) as u32;
        // SAFETY: the listener takes no item, and none is given to it.
        for flags in [bin, bin | other] {
            let (seen, sink) = listener();
            assert!(unsafe { sink.PreDeleteItem(flags, None) }.is_ok());
            assert_eq!(seen.get(), Seen::Nothing);
        }
        for flags in [0, other, !bin] {
            let (seen, sink) = listener();
            let refused = unsafe { sink.PreDeleteItem(flags, None) };
            assert_eq!(refused.unwrap_err().code(), E_ABORT);
            // What Windows reports afterwards does not change the reason.
            unsafe { sink.PostDeleteItem(flags, None, E_ABORT, None) }.unwrap();
            assert_eq!(seen.get(), Seen::Refused);
        }
    }

    #[test]
    fn success_without_an_item_in_the_bin_is_no_success() {
        // SAFETY: the listener takes no item, and none is given to it.
        let (seen, sink) = listener();
        unsafe { sink.PostDeleteItem(0, None, HRESULT(0), None) }.unwrap();
        assert_eq!(seen.get(), Seen::Refused);
        let (seen, sink) = listener();
        let code = COPYENGINE_E_SHARING_VIOLATION_SRC;
        unsafe { sink.PostDeleteItem(0, None, code, None) }.unwrap();
        assert_eq!(seen.get(), Seen::Failed(code));
        assert_eq!(reason(code).raw_os_error(), Some(32));
        let system = |code| reason(windows_core::Error::from(code).code());
        assert_eq!(system(ERROR_SHARING_VIOLATION).raw_os_error(), Some(32));
        assert_eq!(
            system(ERROR_ACCESS_DENIED).kind(),
            ErrorKind::PermissionDenied
        );
        let large = reason(COPYENGINE_E_RECYCLE_SIZE_TOO_BIG);
        assert_eq!(large.kind(), ErrorKind::Unsupported);
        let text = reason(COPYENGINE_E_USER_CANCELLED).to_string();
        assert!(text.contains("0x80270000"), "{text}");
    }

    #[test]
    fn the_drive_of_windows_is_fixed() {
        let folder = std::env::var_os("SystemRoot").unwrap();
        assert_eq!(drive_type(&Path::new(&folder).join("none.zip")), 3);
        assert_eq!(drive_type(Path::new("")), 0);
    }
}
