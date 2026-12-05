<div align="center">

[EN](docs/CONTRIBUTING.en.md) | **繁中**

<img src="src-tauri/icons/icon.png" alt="" width="64">

</div>

# 貢獻指南

霧宿啟動器接受錯誤修復、功能、測試、美術與文件更新。一般貢獻使用 Fork 與 Pull Request；維護者也經 Pull Request 合併，`main` 不直接推送。

程式碼的寫法照霧宿旗下所有專案共用的 **[Mistinn Code Style](CODE_STYLE.md)**：Tab 縮排、英式英文註解、行註解是不加句號的片語，以及各語言的細則。這份指南只寫啟動器自己的事。

## 變更範圍

局部修正與文件更新可以直接提交 PR。新增依賴、改變資料位置或檔案格式（`launcher.json`、`accounts.dat`、`playtime.json`、實例與備份資料夾）、改變三種模式的數值，以及動到登入流程的變更，請先開 Issue 說明目的與相容性，再動手實作。

## 開工之前

- **先看 Issue。** 動手做新功能前，先到 Issue 確認有沒有人已經說要做，並看看有沒有同樣內容的 PR 已經合併。有人在做的話，請在那個 Issue 留言協調，不要重複做。
- **錯誤先開 Issue。** 發現錯誤請開 Issue 描述重現方式，附上「匯出問題回報」產生的 zip。沒有對應 Issue、直接送來的修正 PR 不會被退回，但會延後查看。
- **錯字請用 Issue 告訴我們。** 錯字、標點與小地方的用詞請直接開 Issue，由團隊一起修。

## 使用 AI 工具

**AI 輔助寫程式是允許的。** 條件如下：

- **要標註。** 在 PR 說明的「AI 輔助」欄勾選有或沒有使用 AI。外部貢獻者的 PR 沒有勾選，CI 不會通過。
- **AI 不是共同作者。** 提交訊息結尾的共同作者行（co-author trailer）不能列 AI 工具。CI 會檢查每一個共同作者都是真人的 GitHub 帳號：要列共同作者，請用對方 GitHub 的 noreply 信箱（`ID+帳號@users.noreply.github.com`）。
- **責任在你身上。** 我們不要求你讀懂 AI 寫出的每一行，但你送出的內容由你負責：出了問題、造成損害，責任歸屬在送出的人。

**Pull Request 必須沒有安全隱患才會合併。** 不論程式出自誰、用什麼工具寫，只要審查或 CI 發現問題，修好之前都不會通過。送出之前請確認：

- 啟動器不經手密碼：微軟登入只用裝置代碼流程，權杖只以 DPAPI 加密後存檔，不寫進紀錄，也不會出現在匯出的問題回報裡。
- 下載的檔案都核對雜湊值（Mojang、Modrinth 用 SHA-1，內嵌模組與啟動器更新用 GitHub 記錄的 SHA-256），檔名與路徑不使用未經檢查的輸入，解壓縮時拒絕指到資料夾外的路徑。
- 會刪除或覆寫玩家資料（世界、帳號、設定）的程式，失敗時要能讓資料留在原處，不能只做到一半。
- `unsafe` 只用在呼叫 Windows API 的地方，每個區塊只做一件事，並寫明為什麼安全（見下方「記憶體」）。
- 新增的依賴是真實存在、仍在維護、沒有已知高風險通報的套件。工具有時會給出不存在的套件名稱，安裝前請自己查證。

註解寫給之後維護的人看：說明程式為什麼這樣做，不要留下與工具的對話或修改過程。

## 開發環境

需要 Rust（MSVC 工具鏈）、Node.js 22、Python 3、Java 25 的 JDK 和 Visual Studio Build Tools。

```powershell
git clone https://github.com/keeiv/mistinn-launcher.git
cd mistinn-launcher
npm ci
.\build.ps1 test
```

第一次建置會從模組最新的 Release 下載要內嵌的 JAR（`scripts/fetch-mod.ps1`），放在不進版本控制的 `src-tauri/resources/mods`。原始碼放在 OneDrive 或含中文的路徑時，一律用 `build.ps1`：它把 Cargo 的輸出放到 `~/.cargo-targets`，並指定 MSVC 工具鏈。

鏽錨工具包（`kit/`，啟動器內嵌的小模組）由 `build.ps1` 每次呼叫 `scripts/build-kit.ps1` 建置，同樣放進 `src-tauri/resources/mods`。它只用遊戲本身的類別，一個 jar 同時給 Fabric 與 NeoForge；新的修正請加在 `config/anchorkit.properties` 的開關底下，並在 `kit/src/selftest` 補上檢查。

### 編輯器設定

倉庫已附上編輯器設定，拉下來打開就照規範寫，不用自己調：

- `.editorconfig`：原始碼（Rust、頁面、樣式、腳本、TOML）用 Tab，顯示寬度 4；JSON、YAML、Markdown、Python 與 PowerShell 用空白。一行上限 140 欄，檔尾換行，去掉行尾空白。
- `rust-toolchain.toml`：第一次執行 cargo 時會自動裝好 CI 用的 rustfmt 與 Clippy。
- `.vscode/`：打開資料夾會建議安裝 rust-analyzer、Tauri、Prettier、ESLint 與 EditorConfig 擴充套件；存檔時自動用 rustfmt 或 Prettier 排版，rust-analyzer 直接以 CI 的嚴格 Clippy 標出問題。
- `.gitattributes`：文字檔在倉庫裡一律存成 LF，取出時依各自的系統轉換；圖片、圖示、字型與內嵌的模組不會被當成文字處理。

Rust 的 `rustfmt.toml` 與頁面的 `.prettierrc.json` 就是這個倉庫的排版規則，所以不另外放 `.clang-format`。

## 美術規範

- **只收原創。** 背景、圖示與介面圖片不接受從其他遊戲、材質包或網路取得的素材。
- **AI 生成的美術完全禁止。** 圖像、圖示、音樂與音效都包括在內。
- **字型**只用開放授權的字型，授權條文放在字型旁邊，並寫進 README 的致謝。
- 背景與圖示取自模組的主選單美術，畫風跟著模組：像素畫、夜霧與鏽色的調色盤（見 `src/style.css` 的 `:root`）。
- 只提交成品（PNG、ICO、字型檔），繪製用的原始檔不要放進倉庫。
- **開發者與主創團隊以外的貢獻者，所有美術素材都要交給團隊人工審查。** PR 有美術素材時，CI 會貼上 `needs-art-review` 標籤並擋下合併，直到團隊成員在 PR 最新的提交上按下核准。請附上啟動器畫面的截圖，並保持「Allow edits by maintainers」勾選。審查沒過時，程式照常合併，素材由開發者從 PR 拿掉。

## 檢查

CI 在每個 Pull Request 跑七組程式檢查，加上三項貢獻檢查，全部通過才能合併。快速的那幾項（排版、ESLint、註釋、名稱）一個指令就能跑完：`npm run check`。提交前請在本機跑一次全部：

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --check
```

```powershell
npm run format:check
```

```powershell
npm run lint
```

```powershell
npm run check:comments
```

```powershell
python scripts/check_names.py
```

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
```

```powershell
.\build.ps1 test
```

改到 `kit/` 時，再跑一次工具包的自我測試。它會開一個隱藏、靜音的遊戲，逐項檢查每個修正後自己關掉，最長十分鐘：

```powershell
.\scripts\build-kit.ps1 -Selftest
```

格式不對時，`cargo fmt --manifest-path src-tauri/Cargo.toml` 與 `npm run format` 會直接改好。

### 程式碼與註釋風格

規則全部寫在 [Mistinn Code Style](CODE_STYLE.md)；這裡列出由哪個工具檢查：

- **排版**：Rust 用 rustfmt（`rustfmt.toml`，`hard_tabs`，一行最多 140 欄）；頁面、樣式與腳本用 Prettier（`.prettierrc.json`，`useTabs`）；`main.js` 另外通過 ESLint。
- **Clippy**：`all` 與 `pedantic` 兩組規則，任何警告都算失敗（`Cargo.toml` 的 `[lints]`）。
- **縮排與文字檔**：`scripts/check_names.py` 檢查原始碼用 Tab、JSON 與 YAML 等用空白，檔尾換行、沒有行尾空白、沒有看不見的控制字元。
- **註釋**：`scripts/check_comments.py` 檢查：
  - 每個 Rust 檔案開頭有 `//!`；模組層級的每個項目，以及 `impl` 裡的每個 `pub fn`，都有 `///`。
  - 每個 JavaScript 檔案開頭與每個頂層函式上方有 `/** */`；CSS 檔案開頭有說明。
  - 行註解的 `//` 後面空一格，結尾不加句號。
  - 註解用英式英文（colour、behaviour、centre、grey），不用第一人稱（we、our、us）。
  - 不用 `/* */` 區塊註解（Rust），註解裡不留 TODO、FIXME、XXX 或 HACK。

### 名稱

由 `scripts/check_names.py` 檢查。視窗（`src/*.js`）和 Rust 只靠名字對話，名字兩邊寫得不一樣時照樣編譯得過，要到玩家按下去才壞，所以：

- 頁面呼叫的每個指令都是註冊在 `generate_handler!` 裡的 `#[tauri::command]`，註冊的每個指令也都有頁面在用。
- 頁面送出的參數就是指令的參數（頁面用 camelCase、Rust 用 snake_case），指令需要的不能漏。
- 頁面監聽的每個事件，Rust 都有發出；Rust 發出的每個事件，也都有頁面在聽。

另外 `scripts/locked-names.json` 鎖住玩家安裝依賴的名字：`tauri.conf.json` 的 identifier 與產品名稱（identifier 一換，對 Windows 就是另一個程式）、指令與事件名稱，以及玩家資料夾 `.mistinn` 底下的資料夾與檔案（`paths.rs` 裡的每一個；搬了就找不到每個玩家的帳號、安裝與備份）。新增時，或確定要改時，執行 `python scripts/check_names.py --update`，把 `locked-names.json` 跟著提交，差異會清楚列出改了什麼。

### 視窗開機

CI 會在 Windows 上建置啟動器，用 `--selftest-window` 開出真正的視窗，等頁面讀完帳號與版本清單後回報；頁面出錯或三分鐘沒有回報就算失敗（`scripts/selftest-window.ps1`）。本機跑法：先 `.\build.ps1 build --no-bundle`，再執行 `.\scripts\selftest-window.ps1 -Exe <建出來的 mistinn-launcher.exe>`。

改到啟動流程（`launch.rs`）時，請再用 `--selftest <版本> <smooth|normal|ultra> <角色名稱>` 實際啟動一次。它會開出真正的遊戲；只想確認啟動流程時，可以在 Java 啟動後直接結束它，結果會印成 `game ended: Outcome { ... }`。

### 記憶體

- `unsafe` 在整個程式碼裡是禁止的（`unsafe_code = "deny"`），只有呼叫 Windows API 的函式用 `#[allow(unsafe_code)]` 個別打開，目前只在 `auth.rs`（DPAPI）與 `hardware.rs`（DXGI）。在其他檔案出現 `unsafe`，CI 會失敗。
- 每個 `unsafe` 區塊只含一個不安全的操作，上方用 `// SAFETY:` 寫明為什麼安全；Windows 配置給啟動器的記憶體一定要釋放，而且只釋放一次。
- 不刻意洩漏記憶體（`mem::forget` 禁用）。
- 依賴每次都用 RustSec 資料庫檢查（`cargo audit`）：有已知漏洞就失敗，不再維護的套件會列出來給審查的人看。

### 貢獻檢查

每個 PR 另外還有三項檢查（`.github/workflows/contribution.yml`），與模組相同：

- **Art review**：開發者與主創團隊以外的貢獻者送來美術素材時，要有團隊成員核准 PR 最新的提交才會通過。
- **AI disclosure**：開發者與主創團隊以外的貢獻者，PR 說明的「AI 輔助」要勾選其中一項。
- **Co-authors**：提交訊息裡列出的每一位共同作者都要是真人的 GitHub 帳號。

沒有連到 Issue 的外部 PR 會被貼上 `no-linked-issue` 標籤，延後查看，但不會被擋下。

### 關於檢查訊息

CI 的訊息語氣可能有點讓人無法接受。

這是這個專案的風格，不會因為有人不喜歡就拿掉。每一則訊息都會明確指出檔案、行號、錯在哪、該怎麼改；挖苦的對象永遠是那一行程式碼，不是寫它的人。維護者自己收到的也是同一句話。

**如果你受不了這種口氣，請不要貢獻此專案。** 這不是氣話，只是我們不打算為了讓每個人都舒服而把訊息改得模糊。

**如果你真的熱愛這個專案，又覺得某則訊息說錯了、看不懂，或越過了「針對程式碼」那條線，請開 Issue 告訴我們。** 附上那則訊息和你的理由；說得有道理，我們就改。

## 提交與 Pull Request

提交訊息與 PR 標題使用 Conventional Commits 前綴，搭配簡潔的繁體中文描述：`feat:`、`fix:`、`docs:`、`style:`、`refactor:`、`test:`、`ci:`、`chore:`。分支名也以同樣的類型開頭（`feat/...`），一個 PR 最好一個提交，以 rebase 合併。

PR 說明照模板填寫：問題與變更後的行為、相關 Issue、AI 輔助、美術素材，以及驗證結果（跑過哪些檢查、看過哪些畫面；只寫真的做過的）。只提交與變更相關的檔案；`node_modules/`、`target/`、`dist/`、`src-tauri/resources/mods/` 與任何金鑰都不得提交。

## 發布

不需要手動發布。`Release` 工作流程每五分鐘檢查一次《霧宿：追放》有沒有新的 Release，有的話就建置一個內嵌新模組的啟動器並發布，tag 為 `v<啟動器版本>-mod.<模組版本>`。建置前會把上面七組檢查全部重跑一次；建置後，要發布的那個 exe 本身會再開一次視窗，內嵌的模組版本也必須和 tag 一致。任何一項沒過就不發布。啟動器本身的程式改了要出新版時，把 `src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 與 `package.json` 的版本號一起調高；合併後一小時內會自動發布，也可以到 Actions 手動執行 `Release`。

## 回報問題

請到[森之宿茶室官網](https://moriteahouse.shizune.life/account)回報，或在本倉庫開 Issue，附上啟動器版本、Windows 版本、重現步驟，以及啟動器「匯出問題回報」產生的 zip（它已經把帳號權杖和使用者資料夾的名稱遮掉）。

## 授權

啟動器以 **AGPL-3.0-only** 授權，完整條文見 [LICENSE](LICENSE)。新貢獻採用相同授權。
