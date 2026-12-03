# 共用主機使用 Rust 後端與 SQLite，保留 HTML 前端

為讓不同裝置操作同一份正式紀錄，由一台共用主機執行 Rust 服務，集中讀寫 SQLite；瀏覽器不直接開啟正式資料庫。改寫範圍是後端與原本放在 PostgreSQL 函式內的業務規則，前端保留 HTML、CSS 與 JavaScript，不改寫為 Rust／WebAssembly。

主要部署位置為目前這台 Windows 電腦。

第一版只供本機與公司內網連線，不直接對公網開放。仍保留既有國別資料與權限範圍。
