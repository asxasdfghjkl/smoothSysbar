# 建置與發佈

`smoothSysbar` 的本機建置與 LanShare 發佈流程。

## 每次建置自動 bump patch

執行 `build.cmd` 時：

1. 先停止執行中的 `smooth.exe`，記住原本是否在執行。
2. 呼叫 `tools\bump-version.ps1`，把 `Cargo.toml` `[workspace.package].version` 的 patch 加 1（例如 `0.5.0` → `0.5.1`）。
3. 執行 `cargo build --release -p smooth-shell`，讓 `Cargo.lock` 同步工作區版本，產出 `target\release\smooth.exe`。
4. 複製為 `dist\smooth.exe`。
5. 發佈到 `D:\LanShare`，檔名固定為 `Smooth-v{version}.exe`（與其他程式一致，不加時間戳或 hash），並移除舊的 `Smooth-v*.exe`。
6. 只有全部都成功，且建置前程式正在執行時，才啟動新的 `dist\smooth.exe`。

注意：

- 版本號是 workspace 版本，程式 `--version` 與更新檢查都讀這個版本。
- 因為每次建置都會改動 `Cargo.toml`（以及 `Cargo.lock`），建置後會留下 version bump 的 working tree 變更。
- 官方 GitHub release 仍需依 [CONTRIBUTING.md](../CONTRIBUTING.md) 在 `CHANGELOG.md` 加上對應版本段落，並建立 `vX.Y.Z` tag；LanShare 檔名只是本機測試／交付用。

## 手動建置

```powershell
cargo build -p smooth-shell --profile fast
target\fast\smooth.exe --try
```

完整檢查：

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace
```
