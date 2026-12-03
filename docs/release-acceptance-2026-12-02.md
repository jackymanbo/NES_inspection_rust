# Windows Release 驗收紀錄：2026 年 12 月 2 日

本紀錄屬於下列 SHA-256 的獨立封裝。後續批次自動續傳的驗收見[總矩陣](migration-matrix.md)，不沿用此份全套結果。

驗收對象：Rust／SQLite schema 28 的 Windows 本機測試包。沿用 HTML 前端，使用合成舊站匯出、獨立暫存 SQLite、照片目錄、loopback 與桌面 Chrome，未連正式環境。

- 開始：2026-12-02 04:54:51 UTC+8。結束：2026-12-02 05:00:04 UTC+8。
- `inspection-local.exe` SHA-256：`6c3a92af4996b8327ad3c77b2a258ea03d7697bb67019e860d5d4d827bb3458a`。
- 原始證據：`%TEMP%\nes-full-acceptance-525ae65454544f33a35f9f12a04ecb23` 下的 `summary.json` 及各套 `.log`。實際測試執行檔路徑記於 JSON。
- 含更新說明的封裝：`%TEMP%\nes-windows-20261202-d5212a46778d43a485df030c064ff554`。重新封裝後，比對執行檔與上述 SHA-256 一致，也比對包內 `WINDOWS.md` 與來源一致。
- 完整執行退出碼：**0**。共 19 套，無自動重跑。`legacy-forms` 含照片缺檔、孤兒、等長改寫和乾淨還原對帳。

| 套件 | 退出碼 | 秒 | 原始日誌 |
| --- | ---: | ---: | --- |
| `preflight` | 0 | 0.89 | `preflight.log` |
| `legacy-forms` | 0 | 28.30 | `legacy-forms.log` |
| `backup` | 0 | 15.93 | `backup.log` |
| `daily-workflow` | 0 | 13.83 | `daily-workflow.log` |
| `catalog` | 0 | 15.59 | `catalog.log` |
| `maintenance` | 0 | 14.79 | `maintenance.log` |
| `scrap` | 0 | 13.38 | `scrap.log` |
| `calendar` | 0 | 8.89 | `calendar.log` |
| `manufacturing` | 0 | 14.14 | `manufacturing.log` |
| `navigation` | 0 | 12.69 | `navigation.log` |
| `accounts` | 0 | 22.95 | `accounts.log` |
| `access-groups` | 0 | 13.42 | `access-groups.log` |
| `dashboards` | 0 | 14.22 | `dashboards.log` |
| `fire-batch` | 0 | 8.49 | `fire-batch.log` |
| `fire-attachment-offline` | 0 | 11.45 | `fire-attachment-offline.log` |
| `crane` | 0 | 17.99 | `crane.log` |
| `environment-api` | 0 | 8.77 | `environment-api.log` |
| `environment` | 0 | 12.76 | `environment.log` |
| `baseline` | 0 | 64.83 | `baseline.log` |

## 同版加驗：跨年保養週期

同一 SHA-256 的封裝，以新增跨年案例的 `--only maintenance` 加驗，退出碼 **0**。預覽從 2024 年 12 月 30 日到 2025 年 1 月 2 日，驗證週保養月底截斷，以及月、季、年保養週期。從九筆候選只提交次年第一週的一筆，確認 SQLite 保留正確年度、計畫範圍與完成日期；重開預覽後已提交的一筆不會再被當成可選。原始證據：`%TEMP%\nes-cross-year-evidence-cf1894da808c4e6b8769596e8d33db63` 的 `summary.json` 與 `maintenance.log`。這是指定套件加驗，不是又跑了一次完整套件。

## 重跑

從 `equipment-inspection/local-server/` 執行 `python verify-release.py <封裝內執行檔> <新證據目錄>`。用已有 Playwright 的 Python 及可用的桌面 Chrome。每套保留原生退出碼與原始輸出。指定 `--only` 只驗指定套，不等同完整執行。

## 尚未結案的範圍

- 本機流程仍需補證據：管理員批次正常填報目前透過原批次畫面手動續傳；逐表群組角色與專項 KPI／四語沒有逐一驗完。
- 暫緩：LINE 通知及 LINE WORKS 整合；舊原始碼保留。
- 外部驗收：實體平板、印表機、內網及真實舊站匯出、副本與密碼雜湊未驗。內網 HTTPS 只提供 [Windows 操作步驟](../local-server/WINDOWS.md)，未安裝代理、未修改防火牆或憑證信任。Chrome PDF 不等同實際列印。
