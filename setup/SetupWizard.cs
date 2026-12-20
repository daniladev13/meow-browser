using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

internal static class MeowBrowserSetup
{
    [STAThread]
    private static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        if (args.Length > 0 && args[0] == "--meow-update")
        {
            try
            {
                int processId;
                if (args.Length != 3 || !Int32.TryParse(args[1], out processId) || processId <= 0)
                    throw new ArgumentException("Invalid update process arguments.");
                ApplyUpdate(processId, args[2]);
            }
            catch (Exception error)
            {
                MessageBox.Show(error.Message, "Meow Browser update failed",
                    MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
            return;
        }

        InstallerOptions previous = null;
        InstallerOptions options;
        while (true)
        {
            using (WelcomeForm welcome = new WelcomeForm(previous))
            {
                if (welcome.ShowDialog() != DialogResult.OK)
                    return;
                options = welcome.Options;
            }
            using (ConfirmationForm confirmation = new ConfirmationForm(options))
            {
                if (confirmation.ShowDialog() != DialogResult.OK)
                {
                    previous = options;
                    continue;
                }
            }
            break;
        }

        using (InstallProgressForm progress = new InstallProgressForm(options))
        {
            if (progress.ShowDialog() != DialogResult.OK)
                return;
        }

        using (CompleteForm complete = new CompleteForm(options))
            complete.ShowDialog();
    }

    private static void ApplyUpdate(int processId, string expectedBrowserPath)
    {
        string browserPath = Path.GetFullPath(expectedBrowserPath);
        string installPath = Path.GetDirectoryName(browserPath);
        bool browserStopped = false;
        string staging = null;
        List<string> installed = new List<string>();
        string[] files =
        {
            "MeowBrowser.exe",
            "MeowEngine.exe",
            "MeowJsWorker.exe",
            "MeowBrowser.ico",
            "License.txt",
            "ThirdPartyNotices.txt"
        };

        if (!String.Equals(Path.GetFileName(browserPath), "MeowBrowser.exe",
            StringComparison.OrdinalIgnoreCase) || !File.Exists(browserPath))
            throw new InvalidOperationException("The running Meow Browser installation could not be located.");

        try
        {
            WaitForBrowserExit(processId, browserPath);
            browserStopped = true;
            WaitForOtherInstances(browserPath, processId);

            staging = Path.Combine(installPath, ".meow-update-" + Guid.NewGuid().ToString("N"));
            string payload = Path.Combine(staging, "payload");
            string backup = Path.Combine(staging, "backup");
            Directory.CreateDirectory(payload);
            Directory.CreateDirectory(backup);
            foreach (string name in files)
                CopyResource(name, Path.Combine(payload, name));

            foreach (string name in files)
            {
                string destination = Path.Combine(installPath, name);
                string stagedFile = Path.Combine(payload, name);
                string backupFile = Path.Combine(backup, name);
                if (File.Exists(destination))
                    File.Move(destination, backupFile);
                File.Move(stagedFile, destination);
                installed.Add(name);
            }

            StartBrowser(browserPath, installPath, "--meow-update-complete");
            try
            {
                Directory.Delete(staging, true);
            }
            catch (Exception cleanupError)
            {
                MessageBox.Show("The update succeeded, but temporary files could not be removed: " +
                    cleanupError.Message, "Meow Browser update", MessageBoxButtons.OK,
                    MessageBoxIcon.Warning);
            }
        }
        catch (Exception error)
        {
            string rollbackError = null;
            if (staging != null && Directory.Exists(staging))
            {
                try
                {
                    string backup = Path.Combine(staging, "backup");
                    for (int i = files.Length - 1; i >= 0; i--)
                    {
                        string name = files[i];
                        string destination = Path.Combine(installPath, name);
                        string backupFile = Path.Combine(backup, name);
                        if (File.Exists(backupFile))
                        {
                            if (File.Exists(destination))
                                File.Delete(destination);
                            File.Move(backupFile, destination);
                        }
                        else if (installed.Contains(name) && File.Exists(destination))
                            File.Delete(destination);
                    }
                    Directory.Delete(staging, true);
                }
                catch (Exception recoveryError)
                {
                    rollbackError = recoveryError.Message;
                }
            }

            if (browserStopped && File.Exists(browserPath) && rollbackError == null)
            {
                try
                {
                    StartBrowser(browserPath, installPath, "--meow-update-failed");
                }
                catch (Exception restartError)
                {
                    rollbackError = "Could not restart the restored browser: " + restartError.Message;
                }
            }

            string message = error.Message;
            if (rollbackError != null)
                message += Environment.NewLine + Environment.NewLine +
                    "Recovery also failed: " + rollbackError;
            MessageBox.Show(message, "Meow Browser update failed",
                MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
    }

    private static void StartBrowser(string browserPath, string installPath, string argument)
    {
        ProcessStartInfo start = new ProcessStartInfo
        {
            FileName = browserPath,
            WorkingDirectory = installPath,
            Arguments = argument,
            UseShellExecute = true
        };
        Process.Start(start);
    }

    private static void WaitForBrowserExit(int processId, string browserPath)
    {
        Process browser;
        try
        {
            browser = Process.GetProcessById(processId);
        }
        catch (ArgumentException)
        {
            // The browser exits before this helper is scheduled on some systems.
            // A missing PID is the expected completed state, not an update failure.
            return;
        }

        using (browser)
        {
            string actualPath;
            try
            {
                ProcessModule module = browser.MainModule;
                if (module == null || String.IsNullOrWhiteSpace(module.FileName))
                {
                    if (browser.HasExited)
                        return;
                    throw new InvalidOperationException("Could not verify the running browser executable.");
                }
                actualPath = Path.GetFullPath(module.FileName);
            }
            catch (InvalidOperationException)
            {
                // The process can terminate between GetProcessById and MainModule.
                if (browser.HasExited)
                    return;
                throw;
            }
            catch (Win32Exception)
            {
                // Windows can revoke access to the process image as it exits.
                if (browser.HasExited)
                    return;
                throw;
            }

            if (!String.Equals(actualPath, browserPath, StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("The update process does not match the running browser.");
            if (!browser.WaitForExit(120000))
                throw new TimeoutException("Meow Browser did not close in time to install the update.");
        }
    }

    private static void WaitForOtherInstances(string browserPath, int parentProcessId)
    {
        DateTime deadline = DateTime.UtcNow.AddSeconds(120);
        while (true)
        {
            bool found = false;
            foreach (Process process in Process.GetProcessesByName("MeowBrowser"))
            {
                using (process)
                {
                    if (process.Id == parentProcessId)
                        continue;
                    string runningPath;
                    try
                    {
                        runningPath = Path.GetFullPath(process.MainModule.FileName);
                    }
                    catch (InvalidOperationException)
                    {
                        continue;
                    }
                    catch (ArgumentException)
                    {
                        continue;
                    }
                    catch (Win32Exception error)
                    {
                        if (process.HasExited)
                            continue;
                        throw new InvalidOperationException(
                            "Could not verify another Meow Browser process before updating.", error);
                    }
                    catch (Exception error)
                    {
                        throw new InvalidOperationException(
                            "Could not verify another Meow Browser process before updating.", error);
                    }
                    if (String.Equals(runningPath, browserPath, StringComparison.OrdinalIgnoreCase))
                    {
                        found = true;
                        break;
                    }
                }
            }
            if (!found)
                return;
            if (DateTime.UtcNow >= deadline)
                throw new TimeoutException(
                    "Close other Meow Browser windows to finish installing the update.");
            Thread.Sleep(500);
        }
    }

    private static void CopyResource(string name, string destination)
    {
        using (Stream input = InstallerResources.Open(name))
        using (FileStream output = new FileStream(destination, FileMode.CreateNew, FileAccess.Write))
            input.CopyTo(output);
    }
}

internal sealed class InstallerOptions
{
    internal bool Russian;
    internal bool DesktopShortcut;
    internal string InstallPath;
}

internal static class InstallerResources
{
    internal static string Version
    {
        get { return Assembly.GetExecutingAssembly().GetName().Version.ToString(3); }
    }
    internal static string Text(bool russian, string english, string russianText)
    {
        return russian ? russianText : english;
    }

    internal static Stream Open(string name)
    {
        Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
        if (stream == null)
            throw new InvalidOperationException("Installer resource is missing: " + name);
        return stream;
    }

    internal static Image LoadLogo()
    {
        using (Stream stream = Open("meow.png"))
        using (Image image = Image.FromStream(stream))
            return new Bitmap(image);
    }

    internal static Icon LoadIcon()
    {
        using (Stream stream = Open("MeowBrowser.ico"))
            return new Icon(stream);
    }
}

internal static class InstallerShapes
{
    internal static GraphicsPath Rounded(Rectangle bounds, int radius)
    {
        GraphicsPath path = new GraphicsPath();
        int diameter = Math.Max(1, Math.Min(radius * 2, Math.Min(bounds.Width, bounds.Height)));
        path.AddArc(bounds.Left, bounds.Top, diameter, diameter, 180, 90);
        path.AddArc(bounds.Right - diameter, bounds.Top, diameter, diameter, 270, 90);
        path.AddArc(bounds.Right - diameter, bounds.Bottom - diameter, diameter, diameter, 0, 90);
        path.AddArc(bounds.Left, bounds.Bottom - diameter, diameter, diameter, 90, 90);
        path.CloseFigure();
        return path;
    }
}

internal sealed class RoundedInstallerButton : Button
{
    protected override void OnSizeChanged(EventArgs e)
    {
        base.OnSizeChanged(e);
        if (Width < 2 || Height < 2) return;
        using (GraphicsPath shape = InstallerShapes.Rounded(ClientRectangle, Height / 2))
        {
            Region previous = Region;
            Region = new Region(shape);
            if (previous != null) previous.Dispose();
        }
    }
}

internal sealed class MeowProgress : Control
{
    private int value;
    internal int Value
    {
        get { return value; }
        set { this.value = Math.Max(0, Math.Min(100, value)); AccessibleDescription = this.value + "%"; Invalidate(); }
    }

    internal MeowProgress()
    {
        DoubleBuffered = true;
        AccessibleRole = AccessibleRole.ProgressBar;
        AccessibleName = "Installation progress";
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        if (Width < 2 || Height < 2) return;
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        using (GraphicsPath track = InstallerShapes.Rounded(ClientRectangle, Height / 2))
        using (SolidBrush neutral = new SolidBrush(Color.FromArgb(239, 232, 225)))
        using (SolidBrush accent = new SolidBrush(Color.FromArgb(245, 138, 57)))
        {
            e.Graphics.FillPath(neutral, track);
            e.Graphics.SetClip(track);
            e.Graphics.FillRectangle(accent, 0, 0, Width * value / 100, Height);
            e.Graphics.ResetClip();
        }
    }
}

internal abstract class WizardForm : Form
{
    protected bool Russian;
    protected Label HeaderTitle;
    protected Label HeaderSubtitle;
    protected static readonly Color Ink = Color.FromArgb(32, 33, 36);
    protected static readonly Color Muted = Color.FromArgb(95, 99, 104);
    protected static readonly Color Accent = Color.FromArgb(245, 138, 57);
    protected static readonly Color Soft = Color.FromArgb(248, 242, 236);
    protected static readonly Color Border = Color.FromArgb(233, 224, 215);

    protected WizardForm(bool russian, int width, int height)
    {
        Russian = russian;
        Text = InstallerResources.Text(russian, "Meow Browser Setup", "Установка Meow Browser");
        ClientSize = new Size(width, height);
        StartPosition = FormStartPosition.CenterScreen;
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        MinimizeBox = false;
        BackColor = Color.White;
        ForeColor = Ink;
        Font = new Font("Segoe UI", 9F);
        Icon = InstallerResources.LoadIcon();
    }

    protected Label Label(string text, int x, int y, int width, int height,
        float size, Color color, FontStyle style, ContentAlignment alignment)
    {
        return new Label
        {
            Text = text,
            Location = new Point(x, y),
            Size = new Size(width, height),
            Font = new Font("Segoe UI", size, style),
            ForeColor = color,
            TextAlign = alignment
        };
    }

    protected Button Button(string text, int x, int y, int width, int height, bool primary)
    {
        Button button = new RoundedInstallerButton
        {
            Text = text,
            Location = new Point(x, y),
            Size = new Size(width, height),
            FlatStyle = FlatStyle.Flat,
            BackColor = primary ? Accent : Soft,
            ForeColor = Ink,
            UseVisualStyleBackColor = false,
            Font = new Font("Segoe UI Semibold", 9F)
        };
        button.FlatAppearance.BorderSize = 0;
        button.FlatAppearance.MouseOverBackColor = primary ? Color.FromArgb(255, 160, 87) : Color.FromArgb(239, 229, 219);
        button.FlatAppearance.MouseDownBackColor = primary ? Color.FromArgb(228, 119, 40) : Color.FromArgb(230, 218, 207);
        return button;
    }

    protected PictureBox Logo(int x, int y, int width, int height)
    {
        return new PictureBox
        {
            Image = InstallerResources.LoadLogo(),
            Location = new Point(x, y),
            Size = new Size(width, height),
            SizeMode = PictureBoxSizeMode.Zoom,
            BackColor = Color.Transparent
        };
    }

    protected void AddHeader(string title, string subtitle, int formWidth)
    {
        Panel header = new Panel
        {
            Location = new Point(0, 0),
            Size = new Size(formWidth, 142),
            BackColor = Color.FromArgb(255, 247, 239)
        };
        header.Controls.Add(Logo(formWidth - 116, 18, 80, 104));
        header.Controls.Add(Label("MEOW BROWSER  ·  v" + InstallerResources.Version, 38, 20, formWidth - 160, 20, 9F,
            Color.FromArgb(156, 77, 25), FontStyle.Bold, ContentAlignment.MiddleLeft));
        HeaderTitle = Label(title, 36, 43, formWidth - 153, 39, 21F,
            Ink, FontStyle.Bold, ContentAlignment.MiddleLeft);
        HeaderSubtitle = Label(subtitle, 39, 86, formWidth - 166, 38, 10F,
            Muted, FontStyle.Regular, ContentAlignment.MiddleLeft);
        header.Controls.Add(HeaderTitle);
        header.Controls.Add(HeaderSubtitle);
        Controls.Add(header);
        Controls.Add(new Panel
        {
            Location = new Point(0, 141),
            Size = new Size(formWidth, 1),
            BackColor = Border
        });
    }
}

internal sealed class WelcomeForm : WizardForm
{
    private readonly ComboBox language = new ComboBox();
    private readonly Label languageLabel;
    private readonly Label pathLabel;
    private readonly Label heading;
    private readonly Label subtitle;
    private readonly Label step;
    private readonly TextBox pathBox = new TextBox();
    private readonly CheckBox desktop = new CheckBox();
    private readonly Button browseButton;
    private readonly Button continueButton;
    private readonly Button cancelButton;
    internal InstallerOptions Options { get; private set; }

    internal WelcomeForm(InstallerOptions previous)
        : base(false, 640, 450)
    {
        AddHeader("Welcome to Meow Browser", "Your browser, your way.", 640);

        heading = Label("Choose your setup options", 38, 163, 560, 30, 15F,
            Ink, FontStyle.Regular, ContentAlignment.MiddleLeft);
        Controls.Add(heading);

        languageLabel = Label("Language", 40, 211, 140, 26, 9F,
            Muted, FontStyle.Regular, ContentAlignment.MiddleLeft);
        Controls.Add(languageLabel);

        language.DropDownStyle = ComboBoxStyle.DropDownList;
        language.Items.Add("English");
        language.Items.Add("Русский");
        language.SelectedIndex = previous != null ? (previous.Russian ? 1 : 0) :
            (System.Globalization.CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "ru" ? 1 : 0);
        language.Location = new Point(190, 207);
        language.Size = new Size(190, 30);
        language.Font = new Font("Segoe UI", 9F);
        Controls.Add(language);

        pathLabel = Label("Install location", 40, 263, 140, 24, 9F,
            Muted, FontStyle.Regular, ContentAlignment.MiddleLeft);
        Controls.Add(pathLabel);

        pathBox.Location = new Point(40, 289);
        pathBox.Size = new Size(442, 30);
        pathBox.Font = new Font("Segoe UI", 9F);
        pathBox.Text = previous == null
            ? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Programs", "MeowBrowser")
            : previous.InstallPath;
        Controls.Add(pathBox);

        browseButton = Button("Browse...", 494, 287, 106, 34, false);
        browseButton.Font = new Font("Segoe UI", 9F);
        browseButton.Click += Browse;
        Controls.Add(browseButton);

        desktop.Text = "Create a desktop shortcut";
        desktop.Location = new Point(40, 337);
        desktop.Size = new Size(300, 26);
        desktop.Checked = previous == null || previous.DesktopShortcut;
        desktop.ForeColor = Ink;
        Controls.Add(desktop);

        subtitle = Label("Meow Browser will be installed for your Windows account.", 40, 370,
            550, 24, 9F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft);
        Controls.Add(subtitle);

        step = Label("Step 1 of 4", 40, 399, 220, 34, 9F,
            Muted, FontStyle.Regular, ContentAlignment.MiddleLeft);
        Controls.Add(step);

        cancelButton = Button("Cancel", 384, 399, 100, 34, false);
        cancelButton.Click += delegate { DialogResult = DialogResult.Cancel; Close(); };
        Controls.Add(cancelButton);
        CancelButton = cancelButton;

        continueButton = Button("Continue", 494, 399, 106, 34, true);
        continueButton.Click += Continue;
        Controls.Add(continueButton);
        AcceptButton = continueButton;

        language.SelectedIndexChanged += LanguageChanged;
        LanguageChanged(language, EventArgs.Empty);
    }

    private void LanguageChanged(object sender, EventArgs args)
    {
        Russian = language.SelectedIndex == 1;
        Text = InstallerResources.Text(Russian, "Meow Browser Setup", "Установка Meow Browser");
        heading.Text = InstallerResources.Text(Russian, "Choose your setup options", "Настройки установки");
        languageLabel.Text = InstallerResources.Text(Russian, "Language", "Язык");
        pathLabel.Text = InstallerResources.Text(Russian, "Install location", "Папка установки");
        browseButton.Text = InstallerResources.Text(Russian, "Browse...", "Обзор...");
        desktop.Text = InstallerResources.Text(Russian, "Create a desktop shortcut", "Создать ярлык на рабочем столе");
        subtitle.Text = InstallerResources.Text(Russian,
            "Meow Browser will be installed for your Windows account.",
            "Meow Browser будет установлен для вашей учётной записи Windows.");
        cancelButton.Text = InstallerResources.Text(Russian, "Cancel", "Отмена");
        continueButton.Text = InstallerResources.Text(Russian, "Continue", "Продолжить");
        step.Text = InstallerResources.Text(Russian, "Step 1 of 4", "Шаг 1 из 4");

        HeaderTitle.Text = InstallerResources.Text(Russian,
            "Welcome to Meow Browser", "Установите Meow Browser");
        HeaderSubtitle.Text = InstallerResources.Text(Russian,
            "Your browser, your way.", "Браузер, который можно настроить под себя.");
    }

    private void Browse(object sender, EventArgs args)
    {
        using (FolderBrowserDialog dialog = new FolderBrowserDialog())
        {
            dialog.Description = InstallerResources.Text(Russian,
                "Choose the installation folder", "Выберите папку установки");
            dialog.SelectedPath = pathBox.Text;
            if (dialog.ShowDialog(this) == DialogResult.OK)
                pathBox.Text = dialog.SelectedPath;
        }
    }

    private void Continue(object sender, EventArgs args)
    {
        try
        {
            string path = Path.GetFullPath(pathBox.Text.Trim());
            if (String.IsNullOrWhiteSpace(path))
                throw new InvalidOperationException(InstallerResources.Text(Russian,
                    "Choose an installation folder.", "Укажите папку установки."));

            Options = new InstallerOptions
            {
                Russian = Russian,
                InstallPath = path,
                DesktopShortcut = desktop.Checked
            };
            DialogResult = DialogResult.OK;
            Close();
        }
        catch (Exception ex)
        {
            MessageBox.Show(this, ex.Message, InstallerResources.Text(Russian,
                "Invalid installation folder", "Неверная папка установки"),
                MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }
}

internal sealed class ConfirmationForm : WizardForm
{
    internal ConfirmationForm(InstallerOptions options)
        : base(options.Russian, 640, 450)
    {
        bool ru = options.Russian;
        AddHeader(
            InstallerResources.Text(ru, "Ready to install?", "Готовы к установке?"),
            InstallerResources.Text(ru, "Please confirm before Meow Browser is installed.",
                "Подтвердите установку Meow Browser."),
            640);

        Controls.Add(Label(
            InstallerResources.Text(ru,
                "Are you sure you want to install Meow Browser on this PC?",
                "Вы действительно хотите установить Meow Browser на этот компьютер?"),
            40, 170, 560, 48, 12F, Ink, FontStyle.Regular, ContentAlignment.MiddleLeft));

        Panel details = new Panel
        {
            Location = new Point(40, 230),
            Size = new Size(560, 94),
            BackColor = Soft
        };
        details.Controls.Add(Label(InstallerResources.Text(ru, "Installation folder", "Папка установки"),
            16, 10, 528, 20, 9F, Muted, FontStyle.Bold, ContentAlignment.MiddleLeft));
        Label path = Label(options.InstallPath, 16, 33, 528, 24, 10F, Ink, FontStyle.Regular, ContentAlignment.MiddleLeft);
        path.AutoEllipsis = true;
        details.Controls.Add(path);
        details.Controls.Add(Label(
            InstallerResources.Text(ru,
                options.DesktopShortcut ? "A desktop shortcut will be created." : "No desktop shortcut will be created.",
                options.DesktopShortcut ? "Будет создан ярлык на рабочем столе." : "Ярлык на рабочем столе создаваться не будет."),
            16, 64, 528, 20, 9F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft));
        Controls.Add(details);
        Controls.Add(Label(InstallerResources.Text(ru, "Your existing browser profile is kept.", "Существующий профиль браузера сохраняется."),
            40, 338, 560, 24, 9F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft));
        Controls.Add(Label(InstallerResources.Text(ru, "Step 2 of 4", "Шаг 2 из 4"),
            40, 399, 220, 34, 9F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft));

        Button back = Button(InstallerResources.Text(ru, "Back", "Назад"), 384, 399, 100, 34, false);
        back.Click += delegate { DialogResult = DialogResult.Cancel; Close(); };
        Controls.Add(back);
        CancelButton = back;

        Button install = Button(InstallerResources.Text(ru, "Install", "Установить"), 494, 399, 106, 34, true);
        install.Click += delegate { DialogResult = DialogResult.OK; Close(); };
        Controls.Add(install);
        AcceptButton = install;
    }
}

internal sealed class InstallProgressForm : WizardForm
{
    private readonly InstallerOptions options;
    private readonly BackgroundWorker worker = new BackgroundWorker();
    private readonly Label message;
    private readonly MeowProgress progress;
    private readonly Label percentage;

    internal InstallProgressForm(InstallerOptions installOptions)
        : base(installOptions.Russian, 640, 450)
    {
        options = installOptions;
        bool ru = options.Russian;

        AddHeader(InstallerResources.Text(ru, "Installing Meow Browser", "Установка Meow Browser"),
            InstallerResources.Text(ru, "Preparing your new browser.", "Подготавливаем браузер к работе."), 640);

        message = Label(InstallerResources.Text(ru, "Preparing files...", "Подготовка файлов..."),
            40, 205, 490, 28, 11F, Ink, FontStyle.Regular, ContentAlignment.MiddleLeft);
        Controls.Add(message);
        percentage = Label("0%", 535, 205, 65, 28, 12F,
            Ink, FontStyle.Bold, ContentAlignment.MiddleRight);
        Controls.Add(percentage);

        progress = new MeowProgress
        {
            Location = new Point(40, 248),
            Size = new Size(560, 12),
            AccessibleName = InstallerResources.Text(ru, "Installation progress", "Ход установки")
        };
        Controls.Add(progress);

        Controls.Add(Label(InstallerResources.Text(ru, "Step 3 of 4", "Шаг 3 из 4"),
            40, 399, 220, 34, 9F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft));

        worker.WorkerReportsProgress = true;
        worker.DoWork += InstallFiles;
        worker.ProgressChanged += ProgressChanged;
        worker.RunWorkerCompleted += InstallCompleted;
        Shown += delegate { worker.RunWorkerAsync(); };
        FormClosing += delegate(object sender, FormClosingEventArgs e)
        {
            if (worker.IsBusy)
                e.Cancel = true;
        };
    }

    private void InstallFiles(object sender, DoWorkEventArgs args)
    {
        BackgroundWorker task = (BackgroundWorker)sender;
        Directory.CreateDirectory(options.InstallPath);
        string[] files =
        {
            "MeowBrowser.exe",
            "MeowEngine.exe",
            "MeowJsWorker.exe",
            "MeowBrowser.ico",
            "License.txt",
            "ThirdPartyNotices.txt"
        };

        for (int i = 0; i < files.Length; i++)
        {
            string statusText = InstallerResources.Text(options.Russian,
                "Installing " + files[i] + "...", "Установка " + files[i] + "...");
            task.ReportProgress(8 + i * 70 / files.Length, statusText);
            CopyResource(files[i], Path.Combine(options.InstallPath, files[i]));
        }

        task.ReportProgress(82, InstallerResources.Text(options.Russian,
            "Creating Start Menu shortcut...", "Создание ярлыка в меню «Пуск»..."));
        string browserPath = Path.Combine(options.InstallPath, "MeowBrowser.exe");
        string iconPath = Path.Combine(options.InstallPath, "MeowBrowser.ico");
        string startMenu = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Meow Browser");
        Directory.CreateDirectory(startMenu);
        CreateShortcut(Path.Combine(startMenu, "Meow Browser.lnk"), browserPath, iconPath, options.InstallPath);

        if (options.DesktopShortcut)
        {
            task.ReportProgress(92, InstallerResources.Text(options.Russian,
                "Creating desktop shortcut...", "Создание ярлыка на рабочем столе..."));
            string desktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
            CreateShortcut(Path.Combine(desktop, "Meow Browser.lnk"), browserPath, iconPath, options.InstallPath);
        }

        task.ReportProgress(100, InstallerResources.Text(options.Russian,
            "Installation complete.", "Установка завершена."));
    }

    private void ProgressChanged(object sender, ProgressChangedEventArgs args)
    {
        progress.Value = args.ProgressPercentage;
        percentage.Text = progress.Value + "%";
        message.Text = args.UserState as string ?? String.Empty;
    }

    private void InstallCompleted(object sender, RunWorkerCompletedEventArgs args)
    {
        if (args.Error != null)
        {
            MessageBox.Show(this, args.Error.Message,
                InstallerResources.Text(options.Russian, "Installation failed", "Ошибка установки"),
                MessageBoxButtons.OK, MessageBoxIcon.Error);
            DialogResult = DialogResult.Abort;
        }
        else
        {
            DialogResult = DialogResult.OK;
        }
        Close();
    }

    private static void CopyResource(string name, string destination)
    {
        using (Stream input = InstallerResources.Open(name))
        using (FileStream output = new FileStream(destination, FileMode.Create, FileAccess.Write))
            input.CopyTo(output);
    }

    private static void CreateShortcut(string shortcutPath, string target,
        string iconPath, string workingDirectory)
    {
        Type shellType = Type.GetTypeFromProgID("WScript.Shell");
        if (shellType == null)
            throw new InvalidOperationException("Windows Script Host is unavailable; cannot create shortcuts.");

        object shell = Activator.CreateInstance(shellType);
        object shortcut = null;
        try
        {
            shortcut = shellType.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod,
                null, shell, new object[] { shortcutPath });
            SetComProperty(shortcut, "TargetPath", target);
            SetComProperty(shortcut, "WorkingDirectory", workingDirectory);
            SetComProperty(shortcut, "Description", "Meow Browser");
            SetComProperty(shortcut, "IconLocation", iconPath + ",0");
            shortcut.GetType().InvokeMember("Save", BindingFlags.InvokeMethod,
                null, shortcut, new object[0]);
        }
        finally
        {
            if (shortcut != null && Marshal.IsComObject(shortcut))
                Marshal.ReleaseComObject(shortcut);
            if (Marshal.IsComObject(shell))
                Marshal.ReleaseComObject(shell);
        }
    }

    private static void SetComProperty(object target, string name, object value)
    {
        target.GetType().InvokeMember(name, BindingFlags.SetProperty, null, target,
            new object[] { value });
    }
}

internal sealed class CompleteForm : WizardForm
{
    private readonly CheckBox launch;
    private readonly InstallerOptions options;

    internal CompleteForm(InstallerOptions installOptions)
        : base(installOptions.Russian, 640, 450)
    {
        options = installOptions;
        bool ru = options.Russian;

        AddHeader(InstallerResources.Text(ru, "You're all set!", "Всё готово!"),
            InstallerResources.Text(ru, "Meow Browser is ready to use.", "Meow Browser готов к работе."), 640);
        Panel success = new Panel { Location = new Point(40, 176), Size = new Size(560, 92), BackColor = Color.FromArgb(234, 246, 237) };
        success.Controls.Add(Label("✓", 18, 16, 52, 52, 25F, Color.FromArgb(38, 111, 64), FontStyle.Bold, ContentAlignment.MiddleCenter));
        success.Controls.Add(Label(InstallerResources.Text(ru, "Installation complete", "Установка завершена"),
            84, 17, 450, 28, 13F, Ink, FontStyle.Bold, ContentAlignment.MiddleLeft));
        success.Controls.Add(Label(InstallerResources.Text(ru, "Version " + InstallerResources.Version + " is installed.", "Установлена версия " + InstallerResources.Version + "."),
            84, 48, 450, 25, 10F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft));
        Controls.Add(success);

        launch = new CheckBox
        {
            Text = InstallerResources.Text(ru, "Launch Meow Browser now", "Запустить Meow Browser"),
            Location = new Point(40, 310),
            Size = new Size(350, 28),
            Checked = true,
            ForeColor = Ink
        };
        Controls.Add(launch);

        Controls.Add(Label(InstallerResources.Text(ru, "Step 4 of 4", "Шаг 4 из 4"),
            40, 399, 220, 34, 9F, Muted, FontStyle.Regular, ContentAlignment.MiddleLeft));
        Button finish = Button(InstallerResources.Text(ru, "Finish", "Готово"),
            494, 399, 106, 34, true);
        finish.Click += Finish;
        Controls.Add(finish);
        AcceptButton = finish;
    }

    private void Finish(object sender, EventArgs args)
    {
        try
        {
            if (launch.Checked)
            {
                string browser = Path.Combine(options.InstallPath, "MeowBrowser.exe");
                System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo
                {
                    FileName = browser,
                    WorkingDirectory = options.InstallPath,
                    UseShellExecute = true
                });
            }
            DialogResult = DialogResult.OK;
            Close();
        }
        catch (Exception ex)
        {
            MessageBox.Show(this, ex.Message,
                InstallerResources.Text(options.Russian, "Could not start Meow Browser", "Не удалось запустить Meow Browser"),
                MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
    }
}
