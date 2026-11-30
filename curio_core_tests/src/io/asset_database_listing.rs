#[cfg(test)]
mod tests {
    use crate::engine::services::ensure_services;
    use curio_core::{AssetDatabaseListing, File};
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::atomic::{AtomicUsize, Ordering},
        thread,
    };

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// A cache-relative path no other test or run uses; removes its files when dropped.
    struct CacheEntry(String);
    impl CacheEntry {
        fn new() -> Self {
            ensure_services();
            CacheEntry(format!("curio_core_tests/{}-{}.bin", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)))
        }
        fn asset(&self) -> String {
            File::join_path(&File::get_cache_path(), &self.0)
        }
        fn meta(&self) -> String {
            File::join_path(&File::get_cache_path(), &format!("{}.meta", self.0))
        }
    }
    impl Drop for CacheEntry {
        fn drop(&mut self) {
            File::delete(&self.asset());
            File::delete(&self.meta());
        }
    }

    /// Serves `count` requests with `status` and `body`, then closes; returns the URL.
    fn serve(status: &'static str, body: &'static [u8], count: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/asset.bin", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming().take(count) {
                let mut stream = stream.unwrap();
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let is_head = buf[..n].starts_with(b"HEAD");
                let header = format!("HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", status, body.len());
                let _ = stream.write_all(header.as_bytes());
                if !is_head {
                    let _ = stream.write_all(body);
                }
            }
        });
        url
    }

    /// A URL on a port nothing listens on.
    fn unreachable_url() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/asset.bin", listener.local_addr().unwrap());
        drop(listener);
        url
    }

    #[test]
    fn remote_error_status_is_not_cached_or_returned() {
        let entry = CacheEntry::new();
        let listing = AssetDatabaseListing::RemoteToCache(entry.0.clone(), serve("404 Not Found", b"<html>not found</html>", 1));

        assert!(listing.fetch_asset(false).is_empty());
        assert!(!File::file_exists(&entry.asset()));
        assert!(!File::file_exists(&entry.meta()));
    }

    #[test]
    fn remote_failed_download_does_not_mark_cache_fresh() {
        let entry = CacheEntry::new();
        let failing = AssetDatabaseListing::RemoteToCache(entry.0.clone(), unreachable_url());
        assert!(failing.fetch_asset(false).is_empty());

        let working = AssetDatabaseListing::RemoteToCache(entry.0.clone(), serve("200 OK", b"asset bytes", 1));
        assert_eq!(working.fetch_asset(false), b"asset bytes");
        assert_eq!(File::read(&entry.asset()), b"asset bytes");
        assert!(File::file_exists(&entry.meta()));
    }

    #[test]
    fn remote_offline_with_stale_cache_returns_cached_copy() {
        let entry = CacheEntry::new();
        let online = AssetDatabaseListing::RemoteToCache(entry.0.clone(), serve("200 OK", b"cached bytes", 1));
        assert_eq!(online.fetch_asset(false), b"cached bytes");

        // force skips the freshness check, so the HEAD request goes to a server that is gone
        let offline = AssetDatabaseListing::RemoteToCache(entry.0.clone(), unreachable_url());
        assert_eq!(offline.fetch_asset(true), b"cached bytes");
    }

    #[test]
    fn remote_head_error_status_keeps_cached_copy() {
        let entry = CacheEntry::new();
        let online = AssetDatabaseListing::RemoteToCache(entry.0.clone(), serve("200 OK", b"cached bytes", 1));
        assert_eq!(online.fetch_asset(false), b"cached bytes");

        let broken = AssetDatabaseListing::RemoteToCache(entry.0.clone(), serve("500 Internal Server Error", b"<html>oops</html>", 2));
        assert_eq!(broken.fetch_asset(true), b"cached bytes");
        assert_eq!(File::read(&entry.asset()), b"cached bytes");
    }
}
