# `just jobs=N <recipe>` caps build and test parallelism for that run (test, test-all, lint, check and anything
# they call); unset (the default) leaves CARGO_BUILD_JOBS, NEXTEST_TEST_THREADS and RUST_TEST_THREADS as inherited,
# or as the tools' own defaults (the CPU count) when not set.
jobs := ""
export CARGO_BUILD_JOBS := if jobs != "" { jobs } else { env_var_or_default('CARGO_BUILD_JOBS', num_cpus()) }
export NEXTEST_TEST_THREADS := if jobs != "" { jobs } else { env_var_or_default('NEXTEST_TEST_THREADS', 'num-cpus') }
export RUST_TEST_THREADS := if jobs != "" { jobs } else { env_var_or_default('RUST_TEST_THREADS', num_cpus()) }

# Bare `just` only lists the recipes
default:
    @just --list

# erc_kicad's differential test exports the test schematics with kicad-cli first (skipped without KiCad).

# The tests. `just test`: all of them (test-all), the same run the landing gate does. `just test --changed`: only
# the workspace crates changed against main and the crates that depend on them, a quick local check before
# landing. Both run the crates with the `mx3` feature (the mx3 part source against a fake mx3) a second time.
test *flags:
    {{ if flags == "--changed" { "changedtests run && changedtests run -- --features berc/mx3" } else { just_executable() + " test-all " + flags } }}

# nextest runs each test in a process of its own: GUI harnesses on parallel threads crash the Vulkan loader. It runs
# no doctests, so cargo test does
# Run every test in the workspace, then erc_parts and berc with the mx3 part source; the hw differential compares a sample of the boards (BERC_HW_FULL: all)
test-all:
    cargo nextest run --workspace --no-fail-fast
    cargo nextest run -p erc_parts -p berc --features erc_parts/mx3,berc/mx3 --no-fail-fast
    cargo test --workspace --doc

# The hw boards (~41) take 30-50 s through kicad-cli; the default `just test` compares a sample of them.

# Run every test with the full hw differential, for CI and before landing
test-full:
    BERC_HW_FULL=1 cargo nextest run --workspace --no-fail-fast
    cargo nextest run -p erc_parts -p berc --features erc_parts/mx3,berc/mx3 --no-fail-fast
    cargo test --workspace --doc

# Clippy with warnings as errors, the format check, and that the book's check pages are current
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p erc_parts -p berc --all-targets --features erc_parts/mx3,berc/mx3 -- -D warnings
    cargo fmt --all --check
    cargo run -q -p erc_book -- docs --check

# Format all code
fmt:
    cargo fmt --all

# Start the better_erc app from this checkout
run:
    cargo run --release -p better_erc_app

# The test schematics have findings on purpose: only a finding that is not in the committed baseline fails. They
# are measured in KiCad's stroke font whatever default font this PC's KiCad has.

# Run berc check on the test schematics, against test_schematics/berc-baseline.json
check:
    cargo run -q -p berc -- check test_schematics/sources --set 'drawing.font=KiCad Font' --baseline test_schematics/berc-baseline.json

# The leading `-`: berc exits 1 on the findings it writes into the baseline.

# Write the baseline `just check` compares with, after a change in what the checks find
check-baseline:
    -cargo run -q -p berc -- check test_schematics/sources --set 'drawing.font=KiCad Font' --format json > test_schematics/berc-baseline.json

# Only the changed schematics are exported again; netlists and pictures are cached by content hash. The tests export netlists only.

# Export the test schematics to netlists and SVG pictures with kicad-cli, the pictures in the light and dark KiCad
# themes of test_schematics/themes
netlists:
    cargo run -p generate_netlists

# Codex reads ~/.agents/skills; Claude Code and Hermes get links there, only where they are installed. A real folder
# of a skill's name is left alone.

# Link the agent skills of .agents/skills into the global skill folders: ~/.agents, ~/.claude, ~/.hermes
skills:
    #!/usr/bin/env bash
    set -eu
    mkdir -p ~/.agents/skills
    for skill in {{justfile_directory()}}/.agents/skills/*/; do
        name=$(basename "$skill")
        for dir in ~/.agents/skills ~/.claude/skills "${HERMES_HOME:-$HOME/.hermes}/skills"; do
            [ -d "$(dirname "$dir")" ] || continue
            target=$HOME/.agents/skills/$name
            [ "$dir" = ~/.agents/skills ] && target=${skill%/}
            link=$dir/$name
            if [ -e "$link" ] && [ ! -L "$link" ]; then echo "$link is a real folder, not linked"; continue; fi
            mkdir -p "$dir"
            ln -sfn "$target" "$link"
        done
    done

# Build the better_erc app, the footprint review and the berc command line tool and install them on this PC through binkeep (the sets of
# deploy/binkeep.toml), the two apps with launcher entry and icon, and link the agent skills
install: skills
    cargo build --profile deploy --locked -p better_erc_app -p better_erc_review -p berc --features berc/mx3
    # The build has the mx3 part source.
    install -Dm644 better_erc_app/deploy/better_erc.desktop target/deploy/deploy/better_erc.desktop
    install -Dm644 better_erc_review/deploy/berc-footprints.desktop target/deploy/deploy/berc-footprints.desktop
    install -Dm644 better_erc_app/assets/icon-256.png ~/.local/share/icons/hicolor/256x256/apps/better_erc.png
    -gtk-update-icon-cache ~/.local/share/icons/hicolor
    binkeep list put better_erc {{justfile_directory()}}/deploy/binkeep.toml
    # the plain copy an older install put where binkeep now links (after the list is accepted, so a refusal keeps it)
    test -L ~/.local/share/applications/better_erc.desktop || rm -f ~/.local/share/applications/better_erc.desktop
    binkeep install better_erc {{justfile_directory()}}/target/deploy
    binkeep install berc-footprints {{justfile_directory()}}/target/deploy
    binkeep install berc {{justfile_directory()}}/target/deploy

# Refuses on local changes (names them, never discards them). No systemd units.

# Bring this PC up to main: pull --ff-only, install, check both --versions against main (works without the release tool)
deploy:
    #!/usr/bin/env bash
    set -eu
    dirty=$(git status --porcelain)
    if [ -n "$dirty" ]; then echo "local changes, not deploying:"; echo "$dirty"; exit 1; fi
    git pull --ff-only
    just install
    for bin in better_erc berc-footprints berc; do \
        $bin --version | grep -q "($(git rev-parse --short HEAD)" || { echo "$bin --version does not show $(git rev-parse --short HEAD):"; $bin --version; exit 1; }; \
        $bin --version; \
    done

kicad := "podman run --rm --userns=keep-id -v $PWD:/w:Z -w /w docker.io/kicad/kicad"

# So each KiCad version's netlist format stays covered by a test (erc_kicad/tests/fixtures/netlist/kicad_versions).

# Export the netlist fixtures again with kicad-cli 8, 9 and 10 from KiCad's container images (podman)
[working-directory: 'erc_kicad/tests/fixtures/netlist/kicad_versions']
netlist-fixtures:
    {{ kicad }}:8.0 kicad-cli sch export netlist -o fixture.kicad8.net fixture.kicad_sch
    {{ kicad }}:9.0 kicad-cli sch export netlist -o fixture.kicad9.net fixture.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o fixture.kicad10.net fixture.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o fixture_kicad10.kicad10.net fixture_kicad10.kicad_sch

# The board copies of erc_kicad's footprint test (erc_kicad/tests/footprint.rs): Test.pretty placed by KiCad 10.

# Place the test footprints on a board again with KiCad 10's Python API (podman)
[working-directory: 'erc_kicad/tests/fixtures/footprints']
footprint-fixture:
    {{ kicad }}:10.0 python3 place.py > placed.kicad_pcb

# The fixtures of erc_kicad's differential test (erc_kicad/tests/differential.rs); local_power uses a KiCad 10 feature.

# Export erc_kicad's fixture netlists again with kicad-cli 8, 9 and 10 from KiCad's container images (podman)
[working-directory: 'erc_kicad/tests/fixtures']
kicad-fixtures:
    {{ kicad }}:8.0 kicad-cli sch export netlist -o connectivity.kicad8.net connectivity.kicad_sch
    {{ kicad }}:9.0 kicad-cli sch export netlist -o connectivity.kicad9.net connectivity.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o connectivity.kicad10.net connectivity.kicad_sch
    {{ kicad }}:8.0 kicad-cli sch export netlist -o hierarchy.kicad8.net hierarchy.kicad_sch
    {{ kicad }}:9.0 kicad-cli sch export netlist -o hierarchy.kicad9.net hierarchy.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o hierarchy.kicad10.net hierarchy.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o local_power.kicad10.net local_power.kicad_sch
    {{ kicad }}:8.0 kicad-cli sch export netlist -o alias.kicad8.net alias.kicad_sch
    {{ kicad }}:9.0 kicad-cli sch export netlist -o alias.kicad9.net alias.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o alias.kicad10.net alias.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o alias_pro.kicad10.net alias_pro.kicad_sch
    {{ kicad }}:10.0 kicad-cli sch export netlist -o bus_pass.kicad10.net bus_pass.kicad_sch

# The book's check pages (docs/checks/<category>/) and the checks' nav in zensical.toml (pictures: just netlists), from the catalogue, the checks' metadata and a run of every test schematic (erc_book)
book:
    cargo run -q -p erc_book -- docs

# Serve the book at http://localhost:8000
docs: book docs-assets
    uv run zensical serve

# Build the book strict into site/
docs-build: book docs-assets
    uv run zensical build --clean --strict

# What the book needs beside its pages, none of it in git: the logo files in docs/assets/logo, the book kit's
# assets (the code colours) and the footer's build stamp with the script that shows its age
docs-assets:
    uv run vz assets
    uv run vz stamp --name better_erc
    mkdir -p docs/assets/logo
    cp assets/logo/mark-light.svg assets/logo/mark-dark.svg assets/logo/better_erc-light.svg assets/logo/better_erc-dark.svg assets/logo/icon-small.svg assets/logo/favicon.ico assets/logo/png/icon-180.png docs/assets/logo/

# Export the logo from assets/logo/logo.typ: SVG of each variant, the PNG files, favicon.ico. Needs typst 0.13 or
# newer, ImageMagick and Montserrat (SIL OFL, not in the repo)
logo: logo-marks logo-lockups logo-icons logo-png

# The mark alone: light, dark, one colour (currentColor)
logo-marks:
    just _logo mark-light.svg mark light
    just _logo mark-dark.svg mark dark
    just _logo mark-mono.svg mark mono
    sed -i 's/#000000/currentColor/g' assets/logo/mark-mono.svg

# The mark with the wordmark, horizontal and stacked, each light, dark and one colour
logo-lockups:
    just _logo better_erc-light.svg horizontal light
    just _logo better_erc-dark.svg horizontal dark
    just _logo better_erc-mono.svg horizontal mono
    just _logo better_erc-stacked-light.svg stacked light
    just _logo better_erc-stacked-dark.svg stacked dark
    just _logo better_erc-stacked-mono.svg stacked mono
    sed -i 's/#000000/currentColor/g' assets/logo/better_erc-mono.svg assets/logo/better_erc-stacked-mono.svg

# The icons: the tile icon, the small one, its PNG sizes and favicon.ico
logo-icons:
    just _logo icon.svg icon
    just _logo icon-small.svg icon-small
    just _logo png/icon-small-16.png icon-small light 16
    just _logo png/icon-small-32.png icon-small light 32
    just _logo png/icon-small-48.png icon-small light 48
    magick assets/logo/png/icon-small-16.png assets/logo/png/icon-small-32.png assets/logo/png/icon-small-48.png assets/logo/favicon.ico

# The large PNG files: apple-touch and app icons, the lockups, the social card
logo-png:
    just _logo png/icon-180.png icon light 180
    just _logo png/icon-512.png icon light 512
    just _logo png/better_erc-light-1280.png horizontal light 1280
    just _logo png/better_erc-dark-1280.png horizontal dark 1280
    just _logo png/social.png social

# One variant: the output's extension picks the format, size is the longer side in pixels (empty: natural size)
_logo out kind theme="light" size="":
    typst compile --ppi 72 --input kind={{kind}} --input theme={{theme}} --input size={{size}} assets/logo/render.typ assets/logo/{{out}}
