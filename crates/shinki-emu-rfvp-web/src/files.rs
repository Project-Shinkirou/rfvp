// SPDX-License-Identifier: MPL-2.0
use rfvp::host_api::*;
use std::sync::Arc;
use wasm_bindgen::prelude::*;
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch,js_name=rfvpReadRange)]
    fn range(path: &str, offset: f64, size: usize) -> Result<Vec<u8>, JsValue>;
    #[wasm_bindgen(catch,js_name=rfvpFileSize)]
    fn size(path: &str) -> Result<f64, JsValue>;
    #[wasm_bindgen(catch,js_name=rfvpList)]
    fn children(path: &str) -> Result<js_sys::Array, JsValue>;
    #[wasm_bindgen(catch,js_name=rfvpSave)]
    fn save(path: &str, data: &[u8]) -> Result<(), JsValue>;
    #[wasm_bindgen(catch,js_name=rfvpDelete)]
    fn remove(path: &str) -> Result<(), JsValue>;
}
pub struct File(String, u64);
impl File {
    fn new(name: &str) -> RfvpResult<Self> {
        let len = size(name).map_err(|_| RfvpError::InvalidArgument)?;
        if !len.is_finite() || len < 0. {
            return Err(RfvpError::NotFound);
        }
        Ok(Self(name.to_owned(), len as u64))
    }
}
impl RfvpFile for File {
    fn len(&mut self) -> RfvpResult<u64> {
        Ok(self.1)
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> RfvpResult<usize> {
        let n = self.1.saturating_sub(offset).min(buf.len() as u64) as usize;
        if n == 0 {
            return Ok(0);
        }
        let data = range(&self.0, offset as f64, n).map_err(|_| RfvpError::Io)?;
        if data.len() != n {
            return Err(RfvpError::EndOfFile);
        }
        buf[..n].copy_from_slice(&data);
        Ok(n)
    }
}
pub struct Files;
impl RfvpStorage for Files {
    fn read(&self, path: &str) -> RfvpResult<Vec<u8>> {
        File::new(path)?.read_to_vec(256 * 1024 * 1024)
    }
    fn exists(&self, path: &str) -> bool {
        File::new(path).is_ok()
    }
    fn write(&self, path: &str, bytes: &[u8]) -> RfvpResult<()> {
        save(path, bytes).map_err(|_| RfvpError::Io)
    }
    fn remove(&self, path: &str) -> RfvpResult<()> {
        remove(path).map_err(|_| RfvpError::Io)
    }
    fn list(&self, path: &str) -> RfvpResult<Vec<String>> {
        children(path)
            .map_err(|_| RfvpError::Io)?
            .iter()
            .map(|s| s.as_string().ok_or(RfvpError::InvalidData))
            .collect()
    }
    fn open(&self, path: &str) -> RfvpResult<Box<dyn RfvpFile + Send>> {
        Ok(Box::new(File::new(path)?))
    }
}
impl RfvpFileSystem for Files {
    type File = File;
    fn open(&mut self, path: &str) -> RfvpResult<File> {
        File::new(path)
    }
    fn metadata(&mut self, path: &str) -> RfvpResult<RfvpFileInfo> {
        Ok(RfvpFileInfo::file(File::new(path)?.1))
    }
    fn storage(&mut self) -> Option<Arc<dyn RfvpStorage>> {
        Some(Arc::new(Files))
    }
    fn game_files(&mut self) -> Option<Arc<dyn RfvpStorage>> {
        self.storage()
    }
    fn write_all(&mut self, path: &str, bytes: &[u8]) -> RfvpResult<()> {
        self.write(path, bytes)
    }
    fn enumerate_by_extension(
        &mut self,
        root: &str,
        ext: &str,
        visit: &mut dyn FnMut(&str, RfvpFileInfo) -> RfvpResult<()>,
    ) -> RfvpResult<()> {
        for name in self.list(root)? {
            if name
                .rsplit_once('.')
                .is_some_and(|(_, ending)| ending.eq_ignore_ascii_case(ext))
            {
                let path = if root == "." {
                    name
                } else {
                    format!("{root}/{name}")
                };
                visit(&path, self.metadata(&path)?)?
            }
        }
        Ok(())
    }
}
