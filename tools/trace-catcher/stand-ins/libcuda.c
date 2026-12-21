/*
 * The contract test's stand-in for the NVIDIA driver's libcuda.so.1, on a test
 * machine with no driver and no card.
 *
 * It defines nothing. Its soname alone lets ldd resolve the carried weaver-spu,
 * so install-carry.sh's resolution check passes. The SPU is placed but never
 * run: each test agent names the stub SPU (tools/spu-stub), so nothing calls
 * into this library. It is never part of a carry set, and the catcher's
 * --apply places it and its teardown removes it.
 *
 * Built by standins.py: gcc -shared -fPIC -Wl,-soname,libcuda.so.1
 */
