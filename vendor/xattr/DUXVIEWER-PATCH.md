Upstream: xattr 0.2.3, MIT/Apache-2.0. See included LICENSE files.

Only source change: use `libc::ENODATA` on Linux/Android instead of the removed `ENOATTR` alias. Required by GPUI 0.2.2's `zed-async-tar` dependency with current libc. Remove this patch when that dependency is updated upstream.
