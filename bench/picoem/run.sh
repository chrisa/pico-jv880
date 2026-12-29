#!/bin/bash
set -eu
cd "$(dirname "$0")/../.."
mkdir -p out
src=out/picoem-src
rev=8e20a82e64ef0a416e21af20edd964138ecd41be
patch="$PWD/bench/picoem/picoem.patch"
if [[ ! -d "$src/.git" ]]; then
    git init -q "$src"
fi
if ! git -C "$src" rev-parse --verify --quiet HEAD >/dev/null; then
    git -C "$src" fetch --depth=1 https://github.com/0x4D44/picoem "$rev"
    git -C "$src" checkout -q --detach "$rev"
fi
[[ $(git -C "$src" rev-parse HEAD) == "$rev" ]] || {
    echo "Expected picoem $rev in $src" >&2
    exit 1
}
if ! git -C "$src" apply --reverse --check "$patch" 2>/dev/null; then
    git -C "$src" apply "$patch"
fi

if [[ -n "${JV_PCM_FULL_CHORD:-}" ]]; then export JV_PCM_CHORD_NOTES=7; fi
target=thumbv8m.main-none-eabihf
elf=target/$target/release/jv880-pcm-ram
features=pcm-picoem
if [[ -n "${JV_PCM_TRACE:-}" ]]; then features+=,pcm-profile; fi
JV_SYS_HZ=400000000 JV_CORE_MV=1500 JV_WAVE_OUT="$PWD/out/picoem-waves.bin" \
cargo build --release -p jv880-firmware --target "$target" --no-default-features --features "$features" --bin jv880-pcm-ram
arm-none-eabi-objcopy -O binary "$elf" out/picoem.bin
arm-none-eabi-nm "$elf" >out/picoem.sym
if [[ -n "${JV_PCM_PC:-}" ]]; then
    cp "$elf" out/pcm-pc.elf
    arm-none-eabi-objdump -dC "$elf" >out/pcm-pc.dis
fi
host=(cargo run --release --locked --manifest-path bench/picoem/Cargo.toml --target-dir target/picoem)
"${host[@]}" --example lda
"${host[@]}" -- "$@"

if [[ -n "${JV_PCM_PC:-}" ]]; then
    caps=(14 16)
    if [[ ${JV_PCM_CHORD_NOTES:-4} != 4 ]]; then caps=($((4 * JV_PCM_CHORD_NOTES))); fi
    python3 bench/picoem/pc_summary.py "${1:-4096}" "${caps[@]}"
fi

if [[ -n "${JV_PCM_TRACE:-}" ]]; then
    python3 bench/picoem/timeline.py
fi
