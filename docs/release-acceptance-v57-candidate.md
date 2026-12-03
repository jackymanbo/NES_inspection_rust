# Windows v57：起重機歷史畫面

- 候選執行檔 SHA-256：`50eff99683849df5401357cf3d4ece2793fb23e68bd05c534937dfcddf2573a7`。
- 套件與原始證據：`local-server/target/windows-test-v57-candidate-0b4ebf2a773544eea4454905d4674527/`。完整 Windows 回歸 **25/25 通過（退出碼 0）**。同 SHA-256 交付包 `local-server/target/windows-test-v57`；原始結果見交付包 `acceptance/full-run/summary.json`。
- Rust 14/14 通過。桌面 Chrome 的 `crane-history-ui` 通過：原部門的現行清單已沒有該台設備，仍可用日檢及月檢頁的「歷史紀錄（唯讀）」依月份找回舊單。已確認舊月檢使用原範本及原照片；新部門現行清單有設備，歷史仍無可查舊單。

指定 Windows 回歸 4/4 通過（`acceptance/targeted/summary.json`）。另用 v56 → v57 實際套件驗證 schema 30 → 30、簽核／照片、離線工作只補傳一次及備份還原後舊執行檔回查，退出碼 0（`acceptance/upgrade-v56-v57.log`）。

歷史索引只回傳獲授權的部門及指定月份的快照摘要，點開單據另由後端查權。它不經填報用的離線佇列或快取。既有填報、列印與照片權限維持原流程；沒有啟用設備調撥、舊單跨部門改寫或同月續作。
