# Benchmarks

Observations from the local verification session on 2026-11-27. Hardware details were not recorded.

One local optimized headless run indexed a synthetic **16,877,991-byte CSV**, **100,001 rows × 20 columns**, in **19 ms backend elapsed time**, **23 ms wall time**, with **20,060 KiB peak process RSS** measured using Python `resource.getrusage`. This measures backend indexing, not GUI memory, GPU allocation or time to first painted frame. It is not a general benchmark or performance guarantee. A separate packaged-PDF inspection rendered its first page at 720 × 1019 pixels in 249 ms on this machine.

See the [verification record](VERIFICATION.md) for the rest of the session.
