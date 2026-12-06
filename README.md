# ProceduraSuite

Edytor budynków: generator proceduralny robi szkic, człowiek (albo Claude przez MCP) dopracowuje go ręcznie, wynikiem jest glTF dla Godota 4 (gra FPP).

Stan: M0 (szkielet workspace'u). Plan: Claude Doc „ProceduraSuite — plan rewrite'u”. Poprzednia wersja: repo `pierzeja` (archiwum).

```sh
cargo run -p procedura-app
cargo xtask check   # później; na razie: fmt + clippy + test + doc, jak w .github/workflows/ci.yml
```

Rustfmt wymaga nightly (`cargo +nightly fmt --all`); reszta na stable.
