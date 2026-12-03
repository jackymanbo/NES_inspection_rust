# Windows v59：原部門批次簽核舊日檢

- 候選執行檔 SHA-256：`1def5ec32c59971d21d3f8c02203d0b0f93c0f77b6d636cf85a314af68b492c9`。
- 套件與原始證據：`local-server/target/windows-test-v59-candidate-d6ec18f024d4449abdbe55a1b4d6a315/`。沿用 SQLite schema 31。
- 指定 Windows 回歸 **4/4** 通過：舊單的單筆及一鍵簽核、日檢、權限群組。Rust **14/14** 通過。
- `daily-bulk-history` 在隔離資料庫將設備換部門及改名，原主管的 Chrome 批次預覽仍列舊代碼 `TEST-01`，可核准舊記錄；新主管沒有這筆可簽。另一筆設備已封存的合格記錄不列入批次，仍留待單筆查核。相同案例在 v58 的舊部門批次按鈕不可用（退出碼 1）。原始結果見 `acceptance/targeted` 及 `acceptance/daily-bulk-v58-negative`。

批次預覽依紀錄部門、快照與後端資格顯示，實際核准仍由後端逐單重查資格、權限、答題版本。沒有開放調撥、生效日、退回後跨部門重送或跨期續作。完整 Windows 回歸 **27/27 通過（退出碼 0）**；同 SHA 的交付包在 `local-server/target/windows-test-v59`，完整結果在 `acceptance/full-run/summary.json`。
