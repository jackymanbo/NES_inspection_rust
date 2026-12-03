# 交接版驗證紀錄

驗證日期：2026-12-03。Windows x64 Release 執行檔 SHA-256：59aa787a38b5787efa5d84da723ba5edd4232dd8a9e0f1b74875b3e360126d8d。

| 驗證 | 結果 |
| --- | --- |
| cargo test --release --locked（MSVC） | 15/15 通過。 |
| `scripts/verify-windows-control.py` | 通過。用含空白的獨立目錄驗證首次設定、四字元登入、BAT 開關、重複啟動、拒絕已占用的埠、正常退出、重啟後讀回日檢照片，以及備份還原比對 1 張照片的位元組。首次密碼提示以安全輸入替身測試。 |
| `verify-release.py` 指定 API 回歸 | 2/2 通過：daily-transfer-safety、equipment-transfer-preview。 |

本次沒有重跑 v65 的 33 套完整驗收，也沒有測試實體設備、正式資料或 LINE WORKS。交接版的正式跨部門調撥仍未完成。完整現況見[開發交接](DEVELOPER-HANDOFF.md)。
