# 開通微軟登入

第三方啟動器不能借用官方啟動器的身分登入。它必須有自己的 Azure 應用程式，而且新的應用程式要**另外向微軟申請 Minecraft API 的使用權限**。在通過之前，登入流程會在最後一步 `login_with_xbox` 收到 HTTP 403。這是微軟的規定，不是程式錯誤。

這件事只有啟動器的擁有者能做。步驟如下。

## 1. 註冊 Azure 應用程式

1. 用你的微軟帳號登入 <https://portal.azure.com>，前往 **Microsoft Entra ID → 應用程式註冊 → 新增註冊**。
2. 名稱填「霧宿啟動器」（或你想給玩家看到的名稱）。
3. **支援的帳戶類型**：選「僅限個人 Microsoft 帳戶」。
4. 重新導向 URI 留空，按下「註冊」。
5. 進入剛建好的應用程式 → **驗證** → 最下面的「允許公用用戶端流程」設為**是**，然後儲存。啟動器用的是裝置代碼流程，需要這個設定。
6. 在「概觀」頁複製 **應用程式 (用戶端) 識別碼**。這串 ID 不算機密，但仍請保管好。

## 2. 申請 Minecraft API 權限

1. 開啟微軟提供的申請表單：<https://aka.ms/mce-reviewappid>。
2. 填入剛才的應用程式識別碼，並說明用途：一個用來啟動《霧宿：追放》與一般 Minecraft Java 版的啟動器，會使用 Xbox Live 登入取得 Minecraft 存取權杖。
3. 送出後等待審核。審核需要多久沒有公開說明，社群裡有人等了幾天，也有人等得更久。

## 3. 把 ID 交給啟動器

官方發布的啟動器已經通過審核，登入功能內建在發布的版本裡，玩家不需要做任何設定。

應用程式識別碼不放在原始碼裡，而是在建置時交給編譯器：

- **發布流程**：識別碼存在倉庫的 Actions secret `MSA_CLIENT_ID`，建置時以環境變數 `MISTINN_MSA_CLIENT_ID` 編進程式。沒有設定就不會發布。
- **自己建置**：從原始碼或分支建出來的版本沒有內建識別碼，微軟登入按鈕會停用。請申請你自己的應用程式，建置前設定 `MISTINN_MSA_CLIENT_ID`，或在啟動器自己的資料夾（`.mistinn`）裡的 `launcher.json` 寫入：

```json
{
  "msa_client_id": "貼上你的應用程式識別碼"
}
```

`launcher.json` 裡有寫的話，以它為準。請不要拿別人的識別碼來用：微軟核准的是那一個啟動器，濫用會讓它被撤銷。

## 登入怎麼運作

1. 啟動器向微軟要一組**裝置代碼**，在畫面上顯示網址和代碼，並在瀏覽器開啟微軟的登入頁，代碼已經帶在網址裡。
2. 玩家在微軟的網頁確認代碼並登入（頁面沒帶上代碼時，自己輸入畫面上的那一組）。**啟動器從頭到尾都不會經手密碼。**
3. 啟動器依序換取 Xbox Live、XSTS 與 Minecraft 的權杖，並確認帳號擁有 Java 版。
4. 權杖用 Windows DPAPI 加密後存在 `accounts.dat`，只有同一個 Windows 使用者解得開。

## 離線帳號

在啟動器輸入角色名稱，按「加入離線帳號」就能使用。離線帳號可在本機遊玩並自訂皮膚，無須設定 `launcher.json`。

參考資料：[Microsoft Authentication Scheme（minecraft.wiki）](https://minecraft.wiki/w/Minecraft_Wiki:Projects/wiki.vg_merge/Microsoft_Authentication_Scheme)
