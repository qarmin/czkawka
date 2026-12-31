
BIN_NAME := "czkawka_cli"
set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]
set export := true

# Android related commands require these env variables to be set in your shell:
# export ANDROID_HOME=~/android-sdk
# export ANDROID_NDK_HOME=~/android-sdk/ndk/26.x.x

adb := "adb"
apk_package := "io.github.qarmin.cedinia"
apk_activity := "android.app.NativeActivity"

mod krokiet

default:
    @just --list

[group('test')]
build_all: && fix
    cargo build --release
    cargo build
    cargo clippy
    cargo test

[group('test')]
itests:
    [ ! -f TestFiles.zip ] && wget https://github.com/qarmin/czkawka/releases/download/6.0.0/TestFiles.zip || true
    cd ci_tester && cargo build --release && cd ..
    cargo build --release --bin czkawka_cli

    RUST_BACKTRACE=1 ci_tester/target/release/ci_tester target/release/czkawka_cli

## run

[group('run')]
run +args:
    cargo run --bin {{args}}

[group('run')]
runr +args:
    cargo run --profile fast_release --bin {{args}}

[group('run')]
runk_wgpu *args:
    cargo run --bin krokiet --no-default-features --features wgpu -- {{args}}

[group('run')]
runk_glow *args:
    cargo run --bin krokiet --no-default-features --features glow -- {{args}}

[group('run')]
runc +args:
    CARGO_PROFILE_DEV_CODEGEN_BACKEND=cranelift cargo +nightly run -Zcodegen-backend --bin {{args}}

# needs: nightly + rust-src + llvm-tools-preview (see `doctor`/`setup`)
[group('run')]
runs +args:
    export RUST_BACKTRACE=1 # or full depending on project
    export ASAN_SYMBOLIZER_PATH=$(which llvm-symbolizer) # Version depends on your system
    export ASAN_OPTIONS="symbolize=1:detect_leaks=0" # Leak check is disabled, because is slow and ususally not needed
    ASAN_OPTIONS="symbolize=1:detect_leaks=0" RUSTFLAGS="-Zsanitizer=address" cargo +nightly run --target x86_64-unknown-linux-gnu --bin {{args}}

[group('run')]
val bin:
    valgrind --leak-check=full --show-leak-kinds=definite --track-origins=yes target/debug/{{bin}}

[group('run')]
valr bin:
    valgrind --leak-check=full --show-leak-kinds=definite --track-origins=yes target/release/{{bin}}


# echo '-1' | sudo tee /proc/sys/kernel/perf_event_paranoid
# // Or permanently
# echo "kernel.perf_event_paranoid = -1" | sudo tee /etc/sysctl.d/99-perf.conf
# sudo sysctl --system

[group('profiling')]
samply bin *args:
    cargo build --bin {{bin}}
    samply record target/debug/{{bin}} {{args}}

[group('profiling')]
samplyrd bin *args:
    cargo build --bin {{bin}} --profile rdebug
    samply record target/rdebug/{{bin}} {{args}}

## setup
# doctor = read-only check that what the rest of this justfile needs is actually
# installed; exits non-zero if something required is missing. Never calls sudo:
# it prints the install command and lets the human decide whether to run it.
# setup = installs whatever `doctor` flags as missing, but only Rust-toolchain-level
# and cargo-installable things; system packages are still print-only.

# read-only health check
[group('setup')]
doctor:
    #!/usr/bin/env bash
    set +e
    fail=0
    check() {
        local name="$1"; shift
        if "$@" >/dev/null 2>&1; then
            printf "  [OK]      %s\n" "$name"
        else
            printf "  [MISSING] %s\n" "$name"
            fail=$((fail + 1))
        fi
    }
    info() {
        local name="$1"; shift
        if "$@" >/dev/null 2>&1; then
            printf "  [OK]      %s\n" "$name"
        else
            printf "  [-]       %s (optional)\n" "$name"
        fi
    }

    echo "Rust toolchain:"
    check "rustc"                      rustc --version
    check "cargo"                      cargo --version
    check "nightly toolchain"          rustup run nightly rustc --version
    check "rustfmt (nightly)"          rustup run nightly cargo fmt --version
    check "clippy"                     cargo clippy --version
    check "cargo-edit (cargo upgrade)" cargo upgrade --version
    check "uv (fix, translations)"     uv --version

    echo ""
    echo "Optional tools (only needed for specific recipes):"
    info "nightly: rust-src (runs)"             bash -c "rustup component list --toolchain nightly --installed | grep -q rust-src"
    info "nightly: llvm-tools-preview (runs)"   bash -c "rustup component list --toolchain nightly --installed | grep -q llvm-tools"
    info "llvm-symbolizer (runs)"               bash -c "command -v llvm-symbolizer"
    info "valgrind (val/valr)"                  valgrind --version
    info "samply (samply/samplyrd)"             samply --version
    info "heaptrack (heaptrack/test_heaptrack)" heaptrack --version
    info "perf (hotspot profiling)"             perf --version
    info "hyperfine (benchmark)"                hyperfine --version
    info "cargo-llvm-lines"                     cargo llvm-lines --version
    info "cargo-bloat"                          cargo bloat --version
    info "cargo-deps"                           bash -c "command -v cargo-deps"
    info "graphviz dot (dependencies_graph)"    dot -V
    info "flamegraph"                           bash -c "command -v flamegraph"
    info "measureme (profiling/timings)"        bash -c "command -v summarize"
    info "ollama (translate deps)"              ollama --version
    info "wget (itests/prepare_binaries)"       wget --version

    echo ""
    echo "Android (just android / androidd):"
    warn() {
        local name="$1" hint="$2"; shift 2
        if "$@" >/dev/null 2>&1; then
            printf "  [OK]      %s\n" "$name"
        else
            printf "  [MISSING] %s  ->  %s\n" "$name" "$hint"
            android_missing=$((android_missing + 1))
        fi
    }
    android_missing=0
    warn "cargo-apk"                  "cargo install cargo-apk --locked (or just setup_android)"  cargo apk --help
    warn "rust target aarch64-linux-android" "rustup target add aarch64-linux-android"    bash -c "rustup target list --installed | grep -qx aarch64-linux-android"
    warn "java (JDK 17)"              "sudo apt install openjdk-17-jdk"                    bash -c "command -v java"
    warn "keytool (test keystore)"    "comes with the JDK"                                 bash -c "command -v keytool"
    warn "ANDROID_HOME is a directory" "export ANDROID_HOME=\$HOME/android-sdk, see just setup_android" bash -c '[ -d "$ANDROID_HOME" ]'
    warn "ANDROID_NDK_HOME is a directory" "export ANDROID_NDK_HOME=\$ANDROID_HOME/ndk/30.0.16138531" bash -c '[ -d "$ANDROID_NDK_HOME" ]'
    warn "SDK platform + build-tools" "sdkmanager \"platforms;android-35\" \"build-tools;35.0.0\"" bash -c '[ -d "$ANDROID_HOME/platforms" ] && [ -d "$ANDROID_HOME/build-tools" ]'
    warn "adb (install/run)"          "sdkmanager platform-tools, add it to PATH"          adb --version
    info "gradle (only for the AAB flow)" gradle --version
    if [ "$android_missing" -gt 0 ]; then
        echo "  $android_missing Android requirement(s) missing - Android recipes will fail (see just setup_android)."
    fi

    echo ""
    if [ "$fail" -eq 0 ]; then
        echo "All required tools present."
    else
        echo "$fail required tool(s) missing - run 'just setup' to install what's installable."
        exit 1
    fi

# installs whatever `doctor` flagged as missing (Rust-toolchain-level and cargo-installable only)
[group('setup')]
setup: setup_sanitizer setup_verify_tools
    #!/usr/bin/env bash
    set -e
    rustup component add clippy
    rustup component add rustfmt --toolchain nightly
    command -v cargo-upgrade >/dev/null 2>&1 || cargo install cargo-edit --locked
    command -v uv >/dev/null 2>&1 || curl -LsSf https://astral.sh/uv/install.sh | sh
    command -v samply >/dev/null 2>&1 || cargo install samply --locked

    echo "System packages not installed here (no sudo) - install manually if missing:"
    command -v valgrind  >/dev/null 2>&1 || echo "  sudo apt install valgrind"
    command -v heaptrack >/dev/null 2>&1 || echo "  sudo apt install heaptrack"
    command -v perf      >/dev/null 2>&1 || echo "  sudo apt install linux-tools-common linux-tools-generic"
    command -v hyperfine >/dev/null 2>&1 || echo "  sudo apt install hyperfine"
    command -v dot       >/dev/null 2>&1 || echo "  sudo apt install graphviz"
    command -v wget      >/dev/null 2>&1 || echo "  sudo apt install wget"
    command -v ollama    >/dev/null 2>&1 || echo "  curl -fsSL https://ollama.com/install.sh | sh"

    echo "Done - run 'just doctor' to verify. Non-standard extras: 'just setup_android' (or 'just setup_all' for everything)."

# standard setup plus every optional, non-standard environment below
[group('setup')]
setup_all: setup setup_android

# Android build env: cargo-apk, Rust target, SDK/NDK in $ANDROID_HOME; needs a JDK (sudo), ~2 GB download, accepts SDK licences, prints shell exports
[group('setup')]
setup_android:
    #!/usr/bin/env bash
    set -euo pipefail
    SDK="${ANDROID_HOME:-$HOME/android-sdk}"
    NDK_VERSION="30.0.16138531"
    CMDLINE_TOOLS_ZIP="commandlinetools-linux-11076708_latest.zip"

    cargo apk --help >/dev/null 2>&1 || cargo install cargo-apk --locked
    rustup target add aarch64-linux-android

    if ! command -v java >/dev/null 2>&1 || ! command -v keytool >/dev/null 2>&1; then
        echo "JDK missing (needed by sdkmanager and keytool) - install it and re-run:  sudo apt install openjdk-17-jdk"
        exit 1
    fi
    command -v unzip >/dev/null 2>&1 || { echo "unzip missing - sudo apt install unzip"; exit 1; }

    if [ ! -x "$SDK/cmdline-tools/latest/bin/sdkmanager" ]; then
        tmp=$(mktemp -d)
        curl -fL -o "$tmp/tools.zip" "https://dl.google.com/android/repository/$CMDLINE_TOOLS_ZIP"
        mkdir -p "$SDK/cmdline-tools"
        unzip -q "$tmp/tools.zip" -d "$tmp"
        rm -rf "$SDK/cmdline-tools/latest"
        mv "$tmp/cmdline-tools" "$SDK/cmdline-tools/latest"
        rm -rf "$tmp"
    fi

    SDKMANAGER="$SDK/cmdline-tools/latest/bin/sdkmanager"
    yes | "$SDKMANAGER" --sdk_root="$SDK" --licenses >/dev/null || true
    "$SDKMANAGER" --sdk_root="$SDK" "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;$NDK_VERSION"

    echo ""
    echo "Add to ~/.bashrc (or ~/.zshrc), reload the shell, then run 'just doctor':"
    echo "  export JAVA_HOME=\"$(dirname "$(dirname "$(readlink -f "$(command -v java)")")")\""
    echo "  export ANDROID_HOME=\"$SDK\""
    echo "  export ANDROID_NDK_HOME=\"$SDK/ndk/$NDK_VERSION\""
    echo "  export PATH=\"\$PATH:$SDK/platform-tools:$SDK/cmdline-tools/latest/bin\""

[group('setup')]
setup_sanitizer:
    rustup install nightly
    rustup component add rust-src --toolchain nightly-x86_64-unknown-linux-gnu
    rustup component add llvm-tools-preview --toolchain nightly-x86_64-unknown-linux-gnu

[group('setup')]
setup_sanitizer_android:
    rustup install nightly
    rustup target add aarch64-linux-android --toolchain nightly
    rustup component add llvm-tools-preview --toolchain nightly


[group('benchmark')]
bench:
    cd czkawka_core && cargo bench
    xdg-open target/criterion/report/index.html

[group('benchmark')]
bench_clean:
    rm -rf target/criterion

# Bumps only incompatible (major) version requirements in Cargo.toml, compatible ones are left to `cargo update` (needs cargo-edit, see `doctor`)
[group('install')]
upgrade:
    cargo upgrade --compatible ignore --incompatible allow
    cargo update

[group('fix')]
clip:
    cargo clippy --fix --allow-dirty --allow-staged --all-features --all-targets
    cargo clippy --fix --allow-dirty --allow-staged -p krokiet --no-default-features --features wgpu --all-targets
    cargo clippy --fix --allow-dirty --allow-staged -p krokiet --no-default-features --features glow --all-targets

[group('fix')]
fix:
    grep -rl --null -F --include='*.rs' --include='*.md' --include='*.ftl' --exclude='AGENTS.md' --exclude='justfile' --exclude='ARCHITECTURE.md' --exclude-dir='.git' --exclude-dir='target' -e '-' -e '-' -e '…' . | xargs -0 -r perl -CSD -i -pe 's/[\x{2013}\x{2014}]/-/g; s/\x{2026}\.?/.../g' || true
    cp misc/pyproject.toml .
    uv sync

    uv run ruff format --line-length 120 --no-cache
    uv run pyrefly check misc

    bash misc/run_checks.sh

    cargo +nightly fmt
    cargo clippy --fix --allow-dirty --allow-staged --all-features --all-targets
    cargo +nightly fmt
    # stable rustfmt warns that the nightly-only import options in .rustfmt.toml aren't
    # available on this channel - harmless noise on every run, so it's silenced here.
    cargo fmt 2>/dev/null

[group('fix')]
fixn:
    cargo +nightly fmt
    cargo +nightly clippy --fix --allow-dirty --allow-staged --all-features --all-targets
    cargo +nightly fmt

[group('benchmark')]
test_resize arg:
    cd misc/test_image_perf; cargo build --release; sudo ./target/release/test_image_perf "{{arg}}"

# Run all normal (non-ignored) tests across the workspace
[group('test')]
test:
    cargo test --workspace

# Run only #[ignore]-marked tests (fuzzers, stress tests, slow tests)
[group('test')]
ignored:
    cargo test --workspace -- --ignored

# Not works, due of edition 2024 and workspaces
[group('profiling')]
unused_features:
    unused-features analyze
    unused-features build-report --input czkawka_cli/report.json
    unused-features build-report --input czkawka_core/report.json
    xdg-open czkawka_cli/report.html
    xdg-open czkawka_core/report.html

##################### VERSION #####################

# Bump version in all crates, UI files and release metadata, e.g. `just change-version 12.0.1`
[group('release')]
change-version version:
    uv run misc/change_version.py {{version}}

##################### LICENSES #####################

# Regenerate the licenses popup text of Cedinia from its Android dependency tree.
[group('release')]
gen_cedinia_licenses:
    cd cedinia && just gen-licenses

##################### ANDROID #####################

# Cedinia on the connected phone, or in the headless emulator when none is connected: build, install, start, follow the log (terminal and tmp/logs/android/logcat.txt), Ctrl+C stops the app; --debug is the quick unoptimized build, --emulator forces the emulator
[group('android')]
android *args:
    bash misc/android_run.sh {{args}}

# the same, but starts the app and returns (screenshot in tmp/screens/android.png)
[group('android')]
androidd *args:
    bash misc/android_run.sh --detach {{args}}

# cold start time of the installed app (no rebuild), logs in tmp/logs/android/startup/: `just android_startup [runs] [wait_s]`
[group('android')]
android_startup *args:
    bash misc/android_startup.sh {{args}}

# records the log of the installed app while you click through a scenario on the phone, saved with a screenshot in tmp/logs/android/capture/: `just android_capture [seconds]`
[group('android')]
android_capture *args:
    bash misc/android_capture.sh {{args}}

# lifecycle checks of the installed app (returns, Back and a new launch, restart after a kill, log scan): `just android_lifecycle [cycles]`
[group('android')]
android_lifecycle *args:
    bash misc/android_lifecycle_check.sh {{args}}

# types Polish letters into a text field of the installed Cedinia through ADB Keyboard (an input method connection test): `just android_ime`
[group('android')]
android_ime:
    bash misc/android_ime_check.sh

# Install and launch a prebuilt APK (e.g. downloaded from CI) without building.
[group('android')]
android_manual apk:
    {{adb}} install -r "{{apk}}"
    {{adb}} shell am start -n {{apk_package}}/{{apk_activity}}

[group('android')]
android_log:
    {{adb}} logcat -s RustStdoutStderr:V *:S

[group('android')]
android_devices:
    {{adb}} devices -l

##################### BENCHMARKS #####################

[group('benchmark')]
prepare_binaries:
    mkdir -p benchmarks
    wget https://github.com/qarmin/czkawka/releases/download/Nightly/linux_czkawka_cli -O benchmarks/czkawka_cli_normal
    cd czkawka_cli; cargo build --release; cd ..; cp target/release/czkawka_cli benchmarks/czkawka_cli_v4
    cd czkawka_cli; cargo build --profile fastest; cd ..; cp target/fastest/czkawka_cli benchmarks/czkawka_cli_fastest

[group('benchmark')]
benchmark media:
    # benchmarks/czkawka_cli_old dup -d /media/rafal/Kotyk
    # benchmarks/czkawka_cli_fastest dup -d /media/rafal/Kotyk -W -N -M -H
    sudo echo "AA" # Ability to run as root is needed later by hyperfine
    #hyperfine --prepare "sudo sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches'; rm cache_duplicates_Blake3_70.bin || true" 'benchmarks/czkawka_cli_fastest dup -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_v4 dup -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_normal dup -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_old image -d "{{ media }}" > /dev/null'
    hyperfine --prepare "sudo sh -c 'sync; echo 3 > /proc/sys/vm/drop_caches'; rm /home/rafal/.cache/czkawka/cache_similar_images_16_Gradient_Nearest_80.bin || true" 'benchmarks/czkawka_cli_fastest image -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_v4 image -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_normal image -d "{{ media }}" -W -N -M -H' 'benchmarks/czkawka_cli_old image -d "{{ media }}" > /dev/null'


[group('benchmark')]
check_compilations:
    git checkout Cargo.toml
    #cargo install --path misc/test_compilation_speed_size
    test_compilation_speed_size misc/test_compilation_speed_size/krokiet.json
    python3 misc/test_compilation_speed_size/generate_md_and_plots.py

[group('misc')]
tags:
    tags=($(git tag --sort=version:refname | grep -v Nightly)); for ((i=0; i<${#tags[@]}-1; i++)); do from=${tags[$i]}; to=${tags[$i+1]}; echo "$from -> $to : $(git diff --shortstat "$from" "$to")"; done; last=${tags[-1]}; echo "$last -> master : $(git diff --shortstat "$last" master)"

[group('install')]
install:
    cargo install --path czkawka_cli --locked
    cargo install --path krokiet --locked

##################### TRANSLATIONS #####################

[group('translations')]
prepare_translations_deps:
    @command -v uv >/dev/null 2>&1 || curl -LsSf https://astral.sh/uv/install.sh | sh
    @command -v ollama >/dev/null 2>&1 || curl -fsSL https://ollama.com/install.sh | sh
    uv sync
    # qwen2.5:7b - fast, but quite bad quality
    # qwen2.5:32b - very slow, still not good quality
    # zongwei/gemma3-translator:4b - not so fast, but looks quite good
    # translategemma:12b - probably very slow - using only for small tasks
    export OLLAMA_VULKAN=1; export HSA_OVERRIDE_GFX_VERSION=10.3.0; ollama pull translategemma:12b

[group('translations')]
translate:
    uv run misc/ai_translate/translate.py czkawka_core/i18n
    uv run misc/ai_translate/translate.py krokiet/i18n
    uv run misc/ai_translate/translate.py cedinia/i18n

[group('translations')]
validate_translations *args: # Available --fix argument, which removes invalid translations
    uv run misc/ai_translate/validate_translations.py czkawka_core/i18n {{args}}
    uv run misc/ai_translate/validate_translations.py krokiet/i18n {{args}}
    uv run misc/ai_translate/validate_translations.py cedinia/i18n {{args}}

# Crowdin allows to import zip file with structured translations
[group('translations')]
pack_translations:
    rm -f i18n_translations.zip
    mkdir -p /tmp/czkawka_i18n
    for lang in czkawka_gui/i18n/*/; do \
        lang_code=$(basename "$lang"); \
        [ "$lang_code" = "en" ] && continue; \
        mkdir -p "/tmp/czkawka_i18n/i18n/$lang_code"; \
        [ -f "czkawka_gui/i18n/$lang_code/czkawka_gui.ftl" ] && cp "czkawka_gui/i18n/$lang_code/czkawka_gui.ftl" "/tmp/czkawka_i18n/i18n/$lang_code/" || true; \
        [ -f "czkawka_core/i18n/$lang_code/czkawka_core.ftl" ] && cp "czkawka_core/i18n/$lang_code/czkawka_core.ftl" "/tmp/czkawka_i18n/i18n/$lang_code/" || true; \
        [ -f "krokiet/i18n/$lang_code/krokiet.ftl" ] && cp "krokiet/i18n/$lang_code/krokiet.ftl" "/tmp/czkawka_i18n/i18n/$lang_code/" || true; \
        [ -f "cedinia/i18n/$lang_code/cedinia.ftl" ] && cp "cedinia/i18n/$lang_code/cedinia.ftl" "/tmp/czkawka_i18n/i18n/$lang_code/" || true; \
    done
    cd /tmp/czkawka_i18n && zip -r - i18n > "{{justfile_directory()}}/i18n_translations.zip"
    rm -rf /tmp/czkawka_i18n
    @echo "Created i18n_translations.zip with all translations (excluding English)"

[group('translations')]
unpack_translations path_to_file:
    @echo "Unpacking translations from {{path_to_file}}..."
    mkdir -p /tmp/czkawka_unpack
    unzip -q "{{path_to_file}}" -d /tmp/czkawka_unpack
    for lang_dir in /tmp/czkawka_unpack/*/; do \
        lang_code=$(basename "$lang_dir"); \
        [ -f "$lang_dir/czkawka_gui.ftl" ] && mkdir -p "czkawka_gui/i18n/$lang_code" && cp "$lang_dir/czkawka_gui.ftl" "czkawka_gui/i18n/$lang_code/" && echo "Copied czkawka_gui.ftl to czkawka_gui/i18n/$lang_code/" || true; \
        [ -f "$lang_dir/czkawka_core.ftl" ] && mkdir -p "czkawka_core/i18n/$lang_code" && cp "$lang_dir/czkawka_core.ftl" "czkawka_core/i18n/$lang_code/" && echo "Copied czkawka_core.ftl to czkawka_core/i18n/$lang_code/" || true; \
        [ -f "$lang_dir/krokiet.ftl" ] && mkdir -p "krokiet/i18n/$lang_code" && cp "$lang_dir/krokiet.ftl" "krokiet/i18n/$lang_code/" && echo "Copied krokiet.ftl to krokiet/i18n/$lang_code/" || true; \
        [ -f "$lang_dir/cedinia.ftl" ] && mkdir -p "cedinia/i18n/$lang_code" && cp "$lang_dir/cedinia.ftl" "cedinia/i18n/$lang_code/" && echo "Copied cedinia.ftl to cedinia/i18n/$lang_code/" || true; \
    done
    rm -rf /tmp/czkawka_unpack
    @echo "Translations unpacked successfully"

[group('misc')]
cache:
    xdg-open ~/.cache/czkawka

[group('misc')]
configc:
    xdg-open ~/.config/czkawka

[group('misc')]
configk:
    xdg-open ~/.config/krokiet


##################### DEBUG SIZE, PERFORMANCE AND OTHERS #####################

[group('setup')]
setup_verify_tools:
    rustup component add llvm-tools-preview
    cargo install cargo-llvm-lines cargo-bloat cargo-deps flamegraph
    cargo install --git https://github.com/rust-lang/measureme crox flamegraph summarize

# Prints lines of certain functions in binary
[group('profiling')]
llvm_lines:
    cargo llvm-lines -p krokiet --bin krokiet | head -40
    cargo llvm-lines -p czkawka_cli --bin czkawka_cli | head -40

# Prints size of functions in binary
[group('profiling')]
bloat_by_function:
    cargo bloat --release --bin czkawka_cli -n 30
    cargo bloat --release --bin krokiet -n 30

# Prints size of crates in binary
[group('profiling')]
bloat_by_crate:
    cargo bloat --release --crates --bin czkawka_cli
    cargo bloat --release --crates --bin krokiet

# Draws dependency graphs of certain binaries(like regex, image, etc)
[group('profiling')]
dependencies_graph:
    cd czkawka_core;cargo deps --all-deps | dot -Tpng > deps.png;cd ..
    cd czkawka_cli;cargo deps --all-deps | dot -Tpng > deps.png;cd ..
    cd krokiet;cargo deps --all-deps | dot -Tpng > deps.png;cd ..

# Shows llvm compilation data summary
[group('profiling')]
profiling profile='debug' mode='build':
    if [ "{{profile}}" = "release" ]; then release_flag="--release"; else release_flag=""; fi; \
    cargo clean; \
    for crate in czkawka_core czkawka_cli krokiet; do \
        cd "$crate"; \
        rm ../*.mm_profdata || true; \
        rm *.mm_profdata || true; \
        RUSTFLAGS="-Zself-profile" cargo +nightly rustc $release_flag; \
        summarize summarize ../*.mm_profdata || true; \
        cd ..; \
    done

# Timings of crates compilation
[group('profiling')]
timings profile='debug' mode='build':
    if [ "{{profile}}" = "release" ]; then release_flag="--release"; else release_flag=""; fi; \
    cargo clean; \
    for crate in czkawka_core czkawka_cli krokiet; do \
        cd "$crate"; \
        rm ../target/cargo-timings/*.html || true; \
        cargo "{{mode}}" $release_flag --timings; \
        cp "$(find ../target/cargo-timings -maxdepth 1 -name '*.html' -print -quit)" "../$crate.html" || true; \
        cd ..; \
    done
    #cargo clean
#    cd czkawka_core; RUSTFLAGS="-Ztime" cargo +nightly rustc; cd ..;
#    cargo clean
#    cd czkawka_cli; RUSTFLAGS="-Ztime" cargo +nightly rustc; cd ..;
#    cargo clean
#    cd krokiet; RUSTFLAGS="-Ztime" cargo +nightly rustc; cd ..;

# Per crate compilation times and ram usage
# This is very verbose, so probably not really useful
[group('profiling')]
time_passes:
    cargo clean
    cd czkawka_core; RUSTFLAGS="-Ztime-passes" cargo +nightly rustc; cd ..;
    cargo clean
    cd czkawka_cli; RUSTFLAGS="-Ztime-passes" cargo +nightly rustc; cd ..;
    cargo clean
    cd krokiet; RUSTFLAGS="-Ztime-passes" cargo +nightly rustc; cd ..;

[group('profiling')]
test_heaptrack:
    cd test && cargo build --profile rdebug
    heaptrack test/target/rdebug/TEST
    heaptrack_gui --appimage-extract-and-run "$(ls -t *.zst | head -n1)"

[group('profiling')]
heaptrack bin:
    cargo build --profile rdebug --bin {{bin}}
    heaptrack target/rdebug/{{bin}}
    heaptrack_gui --appimage-extract-and-run "$(ls -t *.zst | head -n1)"

[group('misc')]
diffs VERSION:
	mkdir -p DIFFS
	git diff --name-only {{VERSION}} HEAD | while read file; do \
		mkdir -p "DIFFS/$(dirname "$file")"; \
		git diff {{VERSION}} HEAD -- "$file" > "DIFFS/$file"; \
	done


# clippy autofix without formatting, for the edit loop
[group('fix')]
fix-noformat:
    cargo clippy --fix --allow-dirty --allow-staged --all-features --all-targets

# checks only: formatting and clippy as errors
[group('fix')]
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-features --all-targets -- -D warnings

# non-Rust dependency sync (npm/python/...), mostly empty for a pure-Rust project
[group('setup')]
sync:
    # cd frontend && npm ci && npm run build

# `just publish`: skips every package whose version is already on crates.io (so a failed run can be repeated), tests and lints the rest, dry-runs the first one and lists the others, then asks; only a capital Y publishes them in order (czkawka_core, czkawka_cli, krokiet). Fails unless the branch is master with a clean tree. Needs `cargo login`.
[group('release')]
publish:
    #!/usr/bin/env bash
    set -euo pipefail
    branch=$(git branch --show-current)
    if [ "$branch" != "master" ]; then
        echo "publish only from the master branch, this is '$branch'" >&2
        exit 1
    fi
    if [ -n "$(git status --porcelain)" ]; then
        echo "publish needs a clean working tree" >&2
        exit 1
    fi
    is_published() {
        local name=$1 version=$2 path
        case ${#name} in
            1) path="1/$name" ;;
            2) path="2/$name" ;;
            3) path="3/${name:0:1}/$name" ;;
            *) path="${name:0:2}/${name:2:2}/$name" ;;
        esac
        curl -fsS "https://index.crates.io/$path" | grep -q "\"vers\":\"$version\""
    }
    pending=()
    for crate in czkawka_core czkawka_cli krokiet; do
        version=$(cargo pkgid -p "$crate" | sed 's/.*[#@]//')
        if is_published "$crate" "$version"; then
            echo "== $crate $version is already published, skipped"
        else
            pending+=("$crate")
        fi
    done
    if [ ${#pending[@]} -eq 0 ]; then
        echo "Everything is published."
        exit 0
    fi
    packages=()
    for crate in "${pending[@]}"; do packages+=(-p "$crate"); done
    cargo test "${packages[@]}" --all-features --no-fail-fast
    cargo clippy --all-targets --all-features "${packages[@]}" -- -D warnings
    echo "== dry run: ${pending[0]}"
    cargo publish --dry-run -p "${pending[0]}"
    for crate in "${pending[@]:1}"; do
        echo "== package listing: $crate (its dry run needs the earlier packages on crates.io)"
        cargo package -p "$crate" --list
    done
    read -r -p "Publish ${pending[*]} to crates.io? Type Y to confirm: " answer
    if [ "$answer" != "Y" ]; then
        echo "Not published."
        exit 1
    fi
    for crate in "${pending[@]}"; do cargo publish -p "$crate"; done

# recipes of tool_crates/file_fixer, e.g. `just file_fixer test` or `just file_fixer publish`
[group('release')]
file_fixer *args:
    cd tool_crates/file_fixer && just {{args}}
