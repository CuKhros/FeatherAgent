# Contributing

Thanks for contributing to FeatherAgent. The project targets **small-model context engineering plus a very lightweight, portable kernel**. Please keep kernel size, startup, and RPC gates from regressing.

## Development environment

- Rust 1.80+, Linux x64 or Windows x64.
- Cross-compiling the Windows package on Linux requires `mingw-w64` and the `x86_64-pc-windows-gnu` target.
- Ollama is optional for real-model integration; `provider-mock` covers the offline tool loop.

## Local checks

```bash
cargo fmt --check
cargo test --all-targets
scripts/version-check.sh
scripts/build-linux.sh
```

Windows cross-build and packaging:

```bash
scripts/build-windows.sh
scripts/package-windows.sh --skip-build
```

One `cargo test` case needs public network and is marked ignored. Run it separately before release:

```bash
cargo test --test integration local_web_search_tool_via_kernel -- --ignored
```

## Commit conventions

- One topic per commit; explain **symptom → root cause → fix → verification**.
- Never commit `target/`, `dist/`, `runtime/`, `data/`, `workspace/`, logs, or any secret.
- When changing the version, update `Cargo.toml` and all `plugins/*/plugin.json`, then run `scripts/version-check.sh`.
- When changing Windows resources or icons, confirm all ten exes contain `.rsrc` and do not depend on MinGW runtime DLLs.
- New platform-specific code must pass both Linux and Windows cross-compilation.

## Branches and review

`main`, `version121-V` and `version121-IV` are maintained by the repository owner and all are protected: external contributors must fork and open a Pull Request (one approval, Code Owner review, conversations resolved), and only the owner can push directly. `main` continues new development; `version121-V` is the current 1.2.1-V patch line, and fixes for that released line go there rather than to `main`; `version121-IV` is the historical 1.2.1-IV line and is frozen by default. Before merging, run `scripts/ci.sh` on the committed tree.

## License

By submitting a contribution you agree to license it under the [MIT License](LICENSE).
