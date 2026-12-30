use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    OpenFileMappingW, UnmapViewOfFile, VirtualQuery,
};
use windows::core::HSTRING;

/// Read-only view of memory that another program shares.
pub struct SharedMemory {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    size: usize,
}

impl SharedMemory {
    /// Returns None while the program that shares it is not running.
    pub fn open(name: &str, signature: &[u8; 4]) -> Option<Self> {
        let memory = unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(name)).ok()?;
            let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
            let mut info = MEMORY_BASIC_INFORMATION::default();
            if !view.Value.is_null() {
                VirtualQuery(Some(view.Value), &mut info, size_of_val(&info));
            }
            Self {
                handle,
                view,
                size: info.RegionSize,
            }
        };
        (memory.u32(0)? == u32::from_be_bytes(*signature)).then_some(memory)
    }

    pub fn u32(&self, offset: usize) -> Option<u32> {
        if offset + 4 > self.size {
            return None;
        }
        Some(unsafe {
            self.view
                .Value
                .cast::<u8>()
                .add(offset)
                .cast::<u32>()
                .read_volatile()
        })
    }

    /// Text of one byte per character, up to the first zero.
    pub fn text(&self, offset: usize, most: usize) -> Option<String> {
        if offset + most > self.size {
            return None;
        }
        let bytes = unsafe { self.view.Value.cast::<u8>().add(offset) };
        let bytes = (0..most).map(|i| unsafe { bytes.add(i).read_volatile() });
        Some(
            bytes
                .take_while(|byte| *byte != 0)
                .map(char::from)
                .collect(),
        )
    }

    pub fn f32(&self, offset: usize) -> Option<f32> {
        self.u32(offset).map(f32::from_bits)
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                let _ = UnmapViewOfFile(self.view);
            }
            let _ = CloseHandle(self.handle);
        }
    }
}
