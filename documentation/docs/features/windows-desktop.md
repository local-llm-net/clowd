# Windows desktop

**Windows preview:** This page describes a development build. The v0.2.0 installer does not include the Desktop page.

Open **Desktop** in the sidebar. Try **Open sound settings** or **Switch to Word**, then select **Suggest action**. The loaded model sees your request. Check the suggestion and select **Approve once** or **Cancel**. A suggestion alone has no effect.

The buttons below work without a model. Open File Explorer, Calculator, Notepad, Paint, Windows Settings, sound or display settings. **Switch windows** lists visible window titles on this PC. Pick one to bring it forward. Clowd does not send this list to the model. **Choose a folder in Explorer** opens a Windows picker.

![Desktop request field, web controls and shortcuts to Windows apps and settings](../assets/images/clowd-desktop.png)

## Browse

**Search DuckDuckGo** sends the search terms to DuckDuckGo in your default browser. **Open in browser** opens the HTTPS address in that browser. Web actions require offline mode to be off in **Settings → Privacy**.

**Read in Clowd** opens a separate text browser. Clowd contacts the public site directly and extracts text and links from HTML pages up to 2 MB. It displays up to 100,000 characters and 100 links. Follow a link by selecting its displayed address. Redirects also require a click. **Back** reloads the previous page.

Enter a goal in **Find a link**, then choose **Suggest a link**. The local model can recommend a link from the list. Review the address before opening it. **Summarize locally** uses up to the first 10,000 characters. Treat summaries and suggestions as fallible.

The reader doesn't run website scripts or use your browser's signed-in sessions. Use your default browser for interactive forms, accounts, downloads and sites that require JavaScript.

## Organize files

Choose **Review and organize documents** to [review a folder](documents-rag.md#adding-a-folder-on-windows). File changes have a separate Windows confirmation. Desktop actions do not grant chat tools general disk access or permission to run arbitrary programs.
