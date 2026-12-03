# Windows 本機測試版 v41：完整驗收、主管導覽與一鍵全數正常

- 執行檔 SHA-256：`1fe437140d7a9e7ac1f313ef19e2c48bbfaeacaade39019e5632809cc437ebb9`。
- 本機測試包：`equipment-inspection/local-server/target/windows-test-v41`。已比對複製後的執行檔 SHA-256。
- `--only daily-workflow --only navigation` 均退出碼 **0**（25.10、18.07 秒）；證據在本機測試包 `acceptance/quick-actions/`。

同腳本在 v40 兩套各退出碼 1：日檢補登按鈕不在內容第一列，主管預設排序也不同。原始日誌在本機測試包 `acceptance/v40-before/`。

預設主管選單採原站工作順序，並保留本機版的設備管理入口。只有已獲授權的主選單路由才渲染標示；現場帳號不因這次修改取得簽核路由。Chrome 驗證英文與西文標示、管理員改排序後重啟仍保留，以及補登的按鈕在最上方、可由鍵盤一鍵標記、列印時隱藏。既有客製選單不被預設值覆寫，這次未強制搬用原站會隱藏的路由或全部原站名稱。

## 完整回歸

2026-12-02 06:38:34 至 06:44:25（UTC+8），`verify-release.py` 完整跑 **20 套、退出碼 0**。`full_suite_passed: true`，使用暫存 SQLite／照片、合成資料與 loopback。原始摘要、日誌及腳本雜湊均在測試包 `acceptance/`。上版另見 [v40 驗收](release-acceptance-v40.md)。
