using System.Diagnostics;
using System.Text.Json;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

internal static class Program
{
    [STAThread]
    static void Main()
    {
        ApplicationConfiguration.Initialize();
        using var window = new Form { Text = "Meow", Width = 1360, Height = 860, MinimumSize = new Size(500, 420) };
        var browser = new WebView2 { Dock = DockStyle.Fill };
        window.Controls.Add(browser);
        window.Shown += async (_, _) =>
        {
            try
            {
                var profile = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Meow", "WebView2");
                var env = await CoreWebView2Environment.CreateAsync(null, profile);
                await browser.EnsureCoreWebView2Async(env);
                var core = browser.CoreWebView2;
                const string origin = "https://meow.invalid";
                const string start = origin + "/index.html?app=1";
                core.SetVirtualHostNameToFolderMapping("meow.invalid", Path.Combine(AppContext.BaseDirectory,"web"), CoreWebView2HostResourceAccessKind.Deny);
                core.Settings.AreHostObjectsAllowed = false;
                core.Settings.IsWebMessageEnabled = true;
                core.NavigationStarting += (_, e) => e.Cancel = e.Uri != start;
                core.NewWindowRequested += (_, e) =>
                {
                    e.Handled = true;
                    if (e.Uri == origin + "/guide.html")
                        Launch(Path.Combine(AppContext.BaseDirectory, "web", "guide.html"));
                };
                core.WebMessageReceived += (_, e) =>
                {
                    if (e.Source != start) return;
                    try
                    {
                        using var message = JsonDocument.Parse(e.WebMessageAsJson);
                        var root = message.RootElement;
                        if (root.ValueKind != JsonValueKind.Object ||
                            !root.TryGetProperty("type", out var kind) || kind.ValueKind != JsonValueKind.String ||
                            kind.GetString() != "open-url" || !root.TryGetProperty("url", out var value) ||
                            value.ValueKind != JsonValueKind.String) return;
                        if (Uri.TryCreate(value.GetString(), UriKind.Absolute, out var url) &&
                            (url.Scheme == "https" || url.Scheme == "http") && url.UserInfo.Length == 0 && url.Host.Length > 0)
                            Launch(url.AbsoluteUri);
                    }
                    catch (JsonException) { }
                };
                core.Navigate(start);
            }
            catch (Exception ex) { MessageBox.Show(ex.Message, "Meow · WebView2"); }
        };
        Application.Run(window);
    }
    static void Launch(string target)
    {
        try { Process.Start(new ProcessStartInfo(target) { UseShellExecute = true }); }
        catch (Exception ex) { MessageBox.Show(ex.Message, "Meow"); }
    }
}
