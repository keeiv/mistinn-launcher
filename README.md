<div align="center">

[EN](docs/README.en.md) | **繁中**

<img src="src-tauri/icons/icon.png" alt="" width="96">

# 霧宿啟動器

**為《霧宿：追放》與《霧宿：森語》準備好一切的 Minecraft 啟動器。**

[![CI](https://github.com/keeiv/mistinn-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/keeiv/mistinn-launcher/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/keeiv/mistinn-launcher?label=release)](https://github.com/keeiv/mistinn-launcher/releases/latest)
![Windows](https://img.shields.io/badge/windows-10%20%7C%2011-0078D4)
![License](https://img.shields.io/badge/license-AGPL--3.0--only-F99549)

[森之宿茶室](https://moriteahouse.shizune.life) ·
[霧宿：追放](https://github.com/keeiv/mistinn-exile) ·
[霧宿：森語](https://github.com/keeiv/mistinn-woodland) ·
[下載](https://github.com/keeiv/mistinn-launcher/releases/latest) ·
[貢獻指南](CONTRIBUTING.md)

</div>

> **可以用微軟帳號登入了**（0.2.0 起）：登入在微軟自己的網頁完成，啟動器不會經手密碼。已經在用的離線帳號照常可用；新的離線帳號需要先登入過一次。

按下「出發」，它會下載遊戲、Java、Fabric、你選的那部《霧宿》與一整套優化模組，並依你的電腦調好設定。

![霧宿啟動器的畫面：左側邊欄是鎏金與森語兩個鐘，選著鎏金；背景是黃昏霧中的海岸，石堤盡頭掛著金鐘，遠處的燈塔亮著燈，金色的光點在空中飄；右上是帳號與設定、最小化、關閉，中間偏右是霧宿：追放的字標，左下是更新內容，右下是出發按鈕與更多選單](docs/images/launcher.png)

> **霜銀版已停止支援（2026-12-22）**：霧宿：追放-霜銀（NeoForge）停在 1.2.9，已不再提供下載，啟動器從 0.4.3 起不再提供。原本的世界還在 `.mistinn/instances/mistinn-frostsilver`，沒有動過，可以用[存檔轉換](https://hydrogen.shizune.life/convert)轉成鎏金再玩。

左邊的側邊欄可以切換 **霧宿：追放-鎏金** 與 **霧宿：森語**。兩部各有自己的背景：追放的燈火會閃、鐘聲會在水面盪開，空中飄著金色光點；森語的樹下有螢火和落葉。遊戲版本、遊玩模式與帳號都在右上的齒輪「遊戲設定」裡。

側邊欄的第三個鐘是 **[霧宿：森語](https://github.com/keeiv/mistinn-woodland)**（Woodland，0.4.0 起可以遊玩）。它是同一片霧裡的另一部作品，不是《追放》的第三個版本：沒有戰鬥，只有一座山谷、八位林客，和五十六個要還給森林的字。選它按下「出發」就好。它有自己的遊戲資料夾（`instances/mistinn-woodland`），存檔和《追放》分開。第一次出發需要連上 GitHub 下載模組；之後連不上 GitHub 時，會用上次下載的那一份。

## 下載

到 [Releases](https://github.com/keeiv/mistinn-launcher/releases) 下載最新版：

- `MistinnLauncher_<版本>_x64-setup.exe`：安裝版。
- `MistinnLauncher_<版本>_portable.exe`：免安裝，直接執行。

每個版本都內嵌一份《霧宿：追放》模組，版本寫在 Release 的標題與 tag 上（例如 `v0.1.0-mod.0.1.0`）。[模組](https://github.com/keeiv/mistinn-exile)發布新版後，一小時內就會自動出一個內嵌新模組的啟動器。

啟動器沒有程式碼簽章，Windows 可能會先顯示「Windows 已保護您的電腦」，按「其他資訊」→「仍要執行」即可。

## 三種模式

啟動器會讀取記憶體、CPU 執行緒和顯示卡（Windows 上透過 DXGI 讀取專用顯示記憶體），替三種模式各自算出適合的數值，並標出建議的那一個。

|                        | 流暢              | 普通              | 超高                                                        |
| ---------------------- | ----------------- | ----------------- | ----------------------------------------------------------- |
| 記憶體                 | 約 1/4，最多 4 GB | 約 1/3，最多 6 GB | 約 2/5，最多 8 GB                                           |
| 視距（弱／中／強顯卡） | 6／8／10          | 8／12／14         | 12／16／24                                                  |
| 畫質                   | 流暢              | 精緻              | 極致（弱顯卡改為精緻）                                      |
| 粒子、雲               | 最少、關          | 減少、快速        | 全部、精緻                                                  |
| 光影                   | 關                | 關                | 顯示記憶體 6 GB 以上時開啟 Iris 與 Complementary Reimagined |

- 記憶體至少留 3 GB 給系統，遊戲至少 2 GB。
- 模擬距離依 CPU 執行緒數設上限。
- 只會改這幾項畫面設定，你在遊戲裡調整的其他選項（按鍵、音量、視野）都會保留。
- 這些是起始值，不保證特定的幀數。

## 模組

依主流的 Fabric 優化包（Fabulously Optimized 等）挑選，每次啟動時都從 Modrinth 取得對應版本的檔案，並用 SHA-1 檢查。

- **一律加入**：Fabric API、Sodium、Sodium Extra、Reese's Sodium Options、Lithium、FerriteCore、ImmediatelyFast、EntityCulling、Dynamic FPS、More Culling、AppleSkin、Mod Menu。
- **超高（強顯卡）**：Iris 與 [Complementary Reimagined](https://modrinth.com/shader/complementary-reimagined) 光影包，從 Modrinth 取得並用它記錄的 SHA-1 檢查；查不到時沿用已下載的那一包。《追放》的新方塊在遊戲裡自己對上這個光影，光影包本身不改。
- **其他版本（一般遊玩）**：再加上 Xaero 小地圖、Xaero 世界地圖、Jade、Mouse Tweaks。
- **霧宿：追放（26.3）**：不另外加小地圖和背包類模組，因為本模組已經內建小地圖和格子背包；另外加上 [e4mc](https://modrinth.com/mod/e4mc)（MIT 授權），讓好友連機不用設定路由器。
- **霧宿：森語（26.3）**：和《追放》的鎏金同一套。山谷的霧由模組自己畫，光影會再蓋一層霧上去，所以森語不開光影。

某個模組在你選的版本沒有對應檔案時，會略過並記在遊戲紀錄裡。啟動器只管理自己放進去的模組，你自己放進 `mods` 的檔案不會被刪掉。

想用自己的一套模組玩其他版本時，到進階設定關掉「霧宿以外的版本，自動裝上效能與地圖模組」：之後那些版本只裝 Fabric，啟動器先前放進去的模組會移走。選單裡的「開啟模組資料夾」會打開目前所選版本的 `mods`。

## 鏽錨工具包

啟動器自己寫的小模組（`anchorkit-<版本>.jar`），內建在啟動器裡，鎏金和森語用的是同一個檔案，玩《霧宿》時自動放進去。它只修遊戲本身用起來卡卡的地方，和上面的優化模組不重疊：

- **換語言不用等**：在語言選單換語言時只換文字，不重新載入全部資源，不會再看到 Mojang 的載入畫面。
- **視窗記得位置**：遊戲視窗開在上次關掉的地方，大小一樣；上次是最大化，就再最大化。那個螢幕拔掉了，就回到主螢幕正中間。
- **輸入法只在打字時作用**（MC-311297）：Windows 上用 OpenGL 時，原版遊戲中沒選文字框，按鍵也會被中文或日文輸入法收走，選字視窗跳出來。現在只有文字框在用時，輸入法才收得到按鍵。

每一項都能在遊戲資料夾的 `config/anchorkit.properties` 改成 `false` 關掉。

工具包還替啟動器做一件沒有開關的事：從啟動器「繼續」或世界清單直接進入世界時，世界的資料夾名稱是在命令列上交給遊戲的，而 Windows 上的 Java 只認得系統語系裡有的字，系統設成英文時，中文名稱會變成一串問號，遊戲就找不到那個世界。所以名稱裡有英數以外的字時，啟動器改用 UTF-8 的十六進位寫給它，由工具包還原。沒有工具包的遊戲版本遇到這種名稱，會照常開到標題畫面。

另外，啟動器會在每個遊戲資料夾裡把這幾個選項改一次，之後你改回來就不會再動：關掉 Ctrl+B 的旁白快捷鍵（旁白本身還在協助工具設定裡）、略過原版的新手提示、略過「按 P 開啟社交互動」的提示，以及不在每次開遊戲時查詢 Realms 的消息。

## 其他版本

版本選單裡可以選任何正式版。選了 26.3 以外的版本時，啟動器會提醒你**這個版本沒有支援《霧宿：追放》**，改用一般模式遊玩。Fabric 沒有支援的舊版本則以原版啟動。

## 更新

啟動器開啟時會向 GitHub 查最新的 Release，和自己是從哪一版、哪一次原始碼提交建置的比對。有新版時，頁尾版本號旁會出現一個小金點「有新版本」，不會打斷任何操作；點它會開啟更新視窗，列出目前與最新的版本和提交。按「立即更新」會下載新版、核對 GitHub 記錄的 SHA-256、替換掉正在執行的啟動器並重新開啟。啟動器所在的資料夾不能寫入時（例如替所有使用者安裝），改為開啟新版的安裝程式。遊戲正在啟動時不能更新。

只有從 Release 下載的版本會檢查更新；自己建置的版本不會。0.1.0 還沒有這個功能，請手動下載一次 0.1.1 以後的版本。

模組也會自己更新。每次出發前，啟動器會看看模組的主倉庫有沒有比內建更新的正式版；有的話先下載（手上那份已經有的部分不再重抓，通常只要幾 MB 到十幾 MB）、核對整份檔案在 GitHub 記錄的 SHA-256，再確認新版仍然是給這個遊戲版本的，才換上去。連不上 GitHub、或新版要求別的遊戲版本時，照舊用手上最新的那份。下載的模組放在 `.mistinn/mod-updates`，每部只留最新的一份。之後啟動器發布新版時，也會把《追放》的新模組內建進去。

《森語》沒有內建在啟動器裡，一律從[它自己的 Release](https://github.com/keeiv/mistinn-woodland/releases) 取得，檢查的方式相同；它出新版時，不用等啟動器更新。

## 加入好友

房主在遊戲裡按 Esc → **世界與連機** → **開放房間**，會拿到一串 `MIST-` 開頭的邀請碼。好友在主頁的 **加入好友** 貼上邀請碼按 **加入**，啟動器就會開啟《霧宿：追放》並直接進到房主的房間，離線帳號也可以。

- 房間經由 e4mc 的公共中繼站對外開放，房主和好友都不用開連接埠。中繼站由 e4mc 的作者經營，遊戲的連線會經過它。
- 邀請碼裡記著房主用的模組版本。版本和你這邊不同時，啟動器會先去拿一次新版模組；還是對不上，就會告訴你兩邊各是哪一版，請兩邊都更新到最新版。
- 帳號的皮膚會交給模組，由模組同步給房裡的每個人；登入帳號的披風也是（離線帳號在其他版本仍然用資源包套用皮膚）。

## 帳號

輸入角色名稱，按「加入離線帳號」就能遊玩，也能自訂皮膚。角色名稱需使用 3 至 16 個英文字母、數字或底線。

**離線帳號需要先登入過一次**（0.2.2 起）：這台電腦要先用微軟帳號登入過一次，才能加入離線帳號；登入過之後就一直可以，即使把那個帳號移除。原本就在用離線帳號的人不受影響，照常使用，也能登入微軟帳號後沿用原本的離線帳號。

按「微軟帳號登入」，瀏覽器會開啟微軟的登入頁，代碼已經帶好，照著按下去即可；頁面沒帶上代碼時，輸入啟動器畫面上的那一組（裝置代碼流程，啟動器不會經手密碼，權杖用 Windows DPAPI 加密保存）。官方發布的版本內建已核准的應用程式；從原始碼自己建置的版本沒有，需要另外申請，步驟見 [docs/microsoft-login.md](docs/microsoft-login.md)。

登入後，帳號旁的「衣櫃」可以看著會轉動的角色換皮膚、選披風（0.2.1 起）。這裡換的是 Minecraft 帳號本身的皮膚與披風，在哪裡遊玩都看得到；披風只能從帳號已經擁有的裡面選。

**沿用離線帳號**：登入後名字與身分都換了，以前用離線帳號玩過的世界和朋友的房間會認不得你。在衣櫃裡選「沿用離線帳號」，霧宿的世界與房間就繼續用那個離線帳號認你，背包與進度都還在，別人看到的仍是你現在的名字。清單裡只有一個離線帳號時，第一次登入會自動沿用它。這需要模組 0.1.25 以上，房主與客人都是。

## 進階設定與存檔備份

頁尾的「進階設定與備份」可以調整：

- **記憶體**：留空時依遊玩模式決定；自訂時可設 1024 MB 到「電腦記憶體減 1.5 GB」之間，模式卡片上會標「自訂」。
- **額外的 Java 參數**：接在啟動器自己的參數後面，同一項以你的為準。含空白的參數請用雙引號括起來，每一項都要以 `-` 開頭。
- **自己的 Java**：貼上 `java.exe` 或 `javaw.exe` 的完整路徑，就不會再下載 Java。版本不對時遊戲會開不起來。
- **存檔備份**：預設開啟。每次出發前，把這個版本的世界各自存成 zip，沒玩過的世界沿用上次存的，不會重存；每一份都能還原當時的全部世界。保留最近 5 份，但全部加起來超過 6 GB 時會從最舊的開始刪（最新的一份一定留著）；世界沒有變動時不會重複備份。備份清單裡可以還原任一份，還原前會先把現在的世界再備份一次，所以還原也能反悔。遊戲執行時不能還原。

## 遊戲當掉時

遊戲不正常結束時，主頁會說明它有沒有留下當機報告，並列出最後幾行輸出，可以直接開啟當機報告。

「匯出問題回報」（當機面板和頁尾都有）會把啟動器版本、硬體、進階設定、模組清單、這次的遊戲輸出、`latest.log` 和最新的當機報告打包成一個 zip，並在檔案總管中選取它。回報問題時附上這個檔案即可。打包前會移除帳號權杖和看起來像權杖的字串，使用者資料夾的路徑也會換成 `%USERPROFILE%`。

## 遊玩時數與更新內容

版本選單上方會顯示這個版本玩了多久、上次是什麼時候。左下角列出所選作品最近幾版的更新內容，並標出你現在會玩到哪一版。連不上 GitHub 時不會顯示。

## 資料位置

全部放在 Windows 漫遊應用程式資料夾裡的 `.mistinn`：`versions`、`libraries`、`assets`、`runtimes`（Java）、`instances`（每個版本各自的遊戲資料夾）、`backups`（存檔備份）、`reports`（匯出的問題回報）、`playtime.json`（遊玩時數）。

## 建置

想參與開發的話，請先讀[貢獻指南](CONTRIBUTING.md)與霧宿旗下專案共用的 [Mistinn Code Style](CODE_STYLE.md)。

需要 Rust（MSVC 工具鏈）、Node.js、Java 25 的 JDK 和 Visual Studio Build Tools。先執行一次 `npm ci` 安裝 Tauri CLI。

```powershell
.\build.ps1 test      # 單元測試
.\build.ps1 dev       # 開發模式
.\build.ps1 build     # 產生安裝程式（NSIS）
```

第一次建置時，`build.ps1` 會執行 `scripts/fetch-mod.ps1`，從模組最新的 Release 下載要內嵌的 JAR（核對 GitHub 記錄的 SHA-256），放在 `src-tauri/resources/mods`。這個資料夾不進版本控制。要內嵌指定版本：`.\scripts\fetch-mod.ps1 -Version 0.1.0`。

鏽錨工具包的原始碼在 `kit/`。每次建置時，`build.ps1` 都會用 `scripts/build-kit.ps1` 建置它（需要 Java 25 的 JDK），放到同一個資料夾；`kit/` 沒有變動時，Gradle 會直接略過。`.\scripts\build-kit.ps1 -Selftest` 會先開一次隱藏、靜音的遊戲，逐項檢查工具包的每個修正。

背景與圖示取自模組的主選單美術。

自動檢查：`mistinn-launcher.exe --selftest <版本> <smooth|normal|ultra> <角色名稱> [霧宿模組 jar]` 會在不開視窗的情況下，完整安裝並啟動一次遊戲；環境變數 `MISTINN_EDITION` 設成 `woodland` 時，改玩森語；`--selftest-update` 會在不開視窗的情況下查詢、下載、核對並替換成最新的 Release（不重新開啟）。

## 授權與致謝

- 像素字型：[Fusion Pixel Font](https://github.com/TakWolf/fusion-pixel-font)，SIL Open Font License 1.1（`src/assets/fonts/Fusion-Pixel-LICENSE.txt`）。
- 模組由 Modrinth 上的原作者發佈，啟動器只在玩家電腦上下載，不重新散佈。
- 光影包：[Complementary Reimagined](https://modrinth.com/shader/complementary-reimagined)（EminGT），從 Modrinth 下載，啟動器不附帶也不修改它。
- 啟動器以 [GNU AGPL-3.0](LICENSE) 授權，與《霧宿：追放》模組相同。
