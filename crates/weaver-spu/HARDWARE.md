# What hardware has run what

Which machines have built this crate and run its suite, and two facts of the build that
a builder meets. `weaver-spu-Spec` section 3.1 names this file for the candle build.

## Building

**The `gguf` feature's build script dies `EEXIST` on its own dangling
symlinks, and it is not a race.** Corrected 2026-08-16; this section previously
called it one and prescribed a sweep written before the mechanism was known.

The fork's `llama-cpp-sys-2` hard-links `libllama.so` and `libggml-*.so` into
three directories under the profile, the root and its `examples` and `deps`,
guarding each with `if !dst.exists()`. **`exists` follows a symlink and
`hard_link` does not.** A `libllama.so -> libllama.so.0` whose target is gone
therefore reads absent to the guard and present to the link, and the unwrap at
`build.rs:1110` panics with `Os { code: 17, kind: AlreadyExists }`. The lines
wander between 1110, 1118 and 1126 because there are three directories.

**`cargo clean -p llama-cpp-sys-2` is not the cure and creates the
condition:** it removes the `.so.0` files and leaves the `.so` symlinks it does
not own. So does anything else that drops the versioned files while the links
survive, which is why **it recurs whenever the feature set changes** - those
directories are shared across feature configurations while the build directory
is not. Observed 2026-08-16 moving from `--features gguf` to
`--all-features`, and again when clippy re-ran the script.

The sweep, from the repo root, all three directories in one act:

    T=${CARGO_TARGET_DIR:-target}/debug
    rm -f $T/lib{llama,ggml}*.so* \
          $T/examples/lib{llama,ggml}*.so* \
          $T/deps/lib{llama,ggml}*.so*

Clearing one directory at a time lets a partial pass repopulate it before the
next panic, which reads as the same failure moving between lines. The sweep
names only the two libraries the build script hard-links, so it cannot take an
unrelated shared object with it, and it honours `CARGO_TARGET_DIR`; a release
build puts the survivors under `release` and needs the same sweep there.

**CUDA 13.3 does not compile the pinned llama.cpp, and one flag gets past
it.** `ggml/src/ggml-cuda/argsort.cu:48` calls `cuda::make_strided_iterator`
and `cuda::make_counting_iterator` behind a guard reading
`CCCL_MAJOR_VERSION >= 3 && CCCL_MINOR_VERSION >= 1`. The toolkit's CCCL
satisfies the guard and does not put those names in scope from `<cub/cub.cuh>`
alone, so the file fails to compile. The header exists, at
`/opt/cuda/include/cccl/cuda/iterator`, and nvcc will force-include it:

    NVCC_APPEND_FLAGS="-include cuda/iterator" \
      cargo build -p weaver-spu --features cuda

Verified 2026-08-16 on CUDA 13.3.73, with `--features gguf`, which then compiled the
engine for the card. Since 2026-08-23 `cuda` does, and `gguf` is on by default. The line
above was not run again. **The flag reaches every nvcc
invocation.** Confine it to the runs that need it rather than exporting it.
This is an incompatibility between the pinned revision and a newer toolkit, not
a code fact, and it is recorded rather than fixed.

## What has been verified, and on what

Two machines, and the coverage they give is uneven in a way worth stating rather than
averaging.

| Machine | Toolkit | Compiles and links | Suite runs on the device |
|---|---|---|---|
| A6000 pair, Ampere | CUDA 13.4.92 | yes | yes |
| RTX PRO Blackwell laptop | CUDA 13.4 | yes | in part |

**The Blackwell row was re-measured 2026-09-26**, at the candle repin to
`aee9af9c`, on CUDA 13.4.92, driver 615.71.09. The crate's suite ran there under
`cuda,gguf`, 211 passing, where a pass also counts a test that skipped for want of an
artifact or a second card. **What ran on the card with its assertions** was ten GGUF
seam tests through llama.cpp's CUDA backend, and four native candle tests against a
Qwen2.5-0.5B safetensors export: the sidecar header, generation through the native
engine, the elected readout over every layer, and the surprisal election. The pair,
sharded, tap-family and pace tests skipped.

**The Ampere row was re-measured 2026-09-26**, at the new pins, cudarc `0.19.10` and
candle `aee9af9c`, on the A6000 pair under CUDA 13.4.92, driver 615.71.09, with the
box's third card, an RTX 2000 Ada, held out of the run. The suite ran there under
`cuda,gguf`, 211 passing, and **no device test skipped**: every artifact the suite reads
was present or named, so the count is of tests that ran with their assertions. What ran
on the pair was the GGUF seam tests through llama.cpp's CUDA backend, the native candle
tests against the Qwen2.5-0.5B safetensors export including the pair's agreement with
the single card and its pace, a sharded Qwen2.5-32B safetensors export serving across
the pair, a 35 GiB GGUF split by layer across the pair and a 64.6 GiB split set admitted
across it, and the readout tap's neutrality on the device. One probe inside a passing
test stayed unverified, the llama family's flush declaration, its vocab-only fixture
carrying no chat template.
