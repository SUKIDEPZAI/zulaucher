using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("VN Launcher Setup")]
[assembly: AssemblyDescription("VN Launcher setup installer (Minecraft: Java Edition)")]
[assembly: AssemblyCompany("zú")]
[assembly: AssemblyProduct("VN Launcher")]
[assembly: AssemblyCopyright("Copyright © 2026 Nguyễn Trọng Việt Anh (Vanh)")]

namespace VNLauncherSetup
{
    public class SetupWizard : Form
    {
        [DllImport("user32.dll")]
        private static extern bool SetProcessDPIAware();

        private int pageIndex = 0;
        private Panel pageWelcome;
        private Panel pageLocation;
        private Panel pageInstalling;
        private Panel pageFinish;

        private TextBox txtInstallDir;
        private CheckBox chkDesktop;
        private CheckBox chkStartMenu;
        private CheckBox chkLaunchNow;

        private Label lblProgressStatus;
        private ProgressBar progressBar;
        private ListBox lstLog;

        private Button btnBack;
        private Button btnNext;
        private Button btnCancel;

        private string installedExePath = "";

        public SetupWizard()
        {
            this.Text = "Trình cài đặt — VN Launcher " + GetAppVersion();
            this.ClientSize = new Size(520, 375);
            this.FormBorderStyle = FormBorderStyle.FixedDialog;
            this.MaximizeBox = false;
            this.StartPosition = FormStartPosition.CenterScreen;
            this.BackColor = Color.FromArgb(240, 240, 240);
            this.Font = new Font("Segoe UI", 9.0f, FontStyle.Regular);

            try
            {
                this.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
            }
            catch { }

            string defaultDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
                ".vn_launcher"
            );

            // Bottom Wizard Bar
            Panel bottomBar = new Panel();
            bottomBar.Dock = DockStyle.Bottom;
            bottomBar.Height = 50;
            bottomBar.BackColor = Color.FromArgb(240, 240, 240);
            bottomBar.Paint += (s, e) =>
            {
                e.Graphics.DrawLine(new Pen(Color.FromArgb(208, 208, 208)), 0, 0, bottomBar.Width, 0);
                e.Graphics.DrawLine(Pens.White, 0, 1, bottomBar.Width, 1);
            };

            btnBack = new Button();
            btnBack.Text = "< Quay lại";
            btnBack.Size = new Size(88, 26);
            btnBack.Location = new Point(236, 13);
            btnBack.UseVisualStyleBackColor = true;
            btnBack.Click += (s, e) => ShowPage(pageIndex - 1);

            btnNext = new Button();
            btnNext.Text = "Tiếp tục >";
            btnNext.Size = new Size(88, 26);
            btnNext.Location = new Point(328, 13);
            btnNext.UseVisualStyleBackColor = true;
            btnNext.Click += OnNextClicked;

            btnCancel = new Button();
            btnCancel.Text = "Huỷ";
            btnCancel.Size = new Size(80, 26);
            btnCancel.Location = new Point(426, 13);
            btnCancel.UseVisualStyleBackColor = true;
            btnCancel.Click += (s, e) => this.Close();

            bottomBar.Controls.Add(btnBack);
            bottomBar.Controls.Add(btnNext);
            bottomBar.Controls.Add(btnCancel);
            this.Controls.Add(bottomBar);

            // Page 0: Welcome
            pageWelcome = CreateSidebarPage(
                "Chào mừng đến với Trình cài đặt VN Launcher",
                "Trình cài đặt này sẽ cài đặt VN Launcher " + GetAppVersion() + " (Minecraft: Java Edition Launcher) do zú phát triển.\r\n\r\n" +
                "• Giao diện Tiếng Việt, mã nguồn mở (MIT)\r\n" +
                "• Tích hợp sẵn bộ 22 Mod Tối Ưu Ultra FPS & mở khóa 1024 đoạn tuỳ chọn\r\n" +
                "• Tự động tải Java & quản lý đa phiên bản độc lập\r\n\r\n" +
                "Nhấn \"Tiếp tục >\" để chọn vị trí cài đặt, hoặc \"Huỷ\" để thoát.",
                false
            );

            // Page 1: Location & Shortcuts
            pageLocation = CreateHeaderPage(
                "Chọn vị trí cài đặt",
                "Chọn thư mục cài đặt VN Launcher và các lối tắt tiện ích."
            );

            Label lblDirIntro = new Label();
            lblDirIntro.Text = "Trình cài đặt sẽ cài đặt VN Launcher vào thư mục dưới đây (mặc định trong AppData).\r\nĐể cài vào thư mục khác, nhấn \"Duyệt...\".";
            lblDirIntro.Location = new Point(24, 76);
            lblDirIntro.Size = new Size(470, 38);
            pageLocation.Controls.Add(lblDirIntro);

            txtInstallDir = new TextBox();
            txtInstallDir.Text = defaultDir;
            txtInstallDir.Location = new Point(24, 120);
            txtInstallDir.Size = new Size(375, 24);
            pageLocation.Controls.Add(txtInstallDir);

            Button btnBrowse = new Button();
            btnBrowse.Text = "Duyệt...";
            btnBrowse.Location = new Point(407, 118);
            btnBrowse.Size = new Size(85, 26);
            btnBrowse.UseVisualStyleBackColor = true;
            btnBrowse.Click += (s, e) =>
            {
                using (FolderBrowserDialog fbd = new FolderBrowserDialog())
                {
                    fbd.Description = "Chọn thư mục cài đặt VN Launcher:";
                    fbd.SelectedPath = txtInstallDir.Text;
                    if (fbd.ShowDialog(this) == DialogResult.OK)
                    {
                        txtInstallDir.Text = fbd.SelectedPath;
                    }
                }
            };
            pageLocation.Controls.Add(btnBrowse);

            GroupBox grpShortcuts = new GroupBox();
            grpShortcuts.Text = "Lối tắt & Tích hợp Windows";
            grpShortcuts.Location = new Point(24, 158);
            grpShortcuts.Size = new Size(468, 92);

            chkDesktop = new CheckBox();
            chkDesktop.Text = "Tạo biểu tượng VN Launcher trên màn hình nền (Desktop)";
            chkDesktop.Checked = true;
            chkDesktop.Location = new Point(16, 26);
            chkDesktop.Size = new Size(430, 22);
            grpShortcuts.Controls.Add(chkDesktop);

            chkStartMenu = new CheckBox();
            chkStartMenu.Text = "Tạo lối tắt trong Start Menu & Tìm kiếm Windows (Win + S)";
            chkStartMenu.Checked = true;
            chkStartMenu.Location = new Point(16, 54);
            chkStartMenu.Size = new Size(430, 22);
            grpShortcuts.Controls.Add(chkStartMenu);

            pageLocation.Controls.Add(grpShortcuts);

            Label lblSpace = new Label();
            lblSpace.Text = "Dung lượng ổ đĩa cần thiết: ~6.8 MB (Cấu hình mặc định có thể đổi lại trong mục Cài đặt của App).";
            lblSpace.ForeColor = Color.FromArgb(90, 90, 90);
            lblSpace.Location = new Point(24, 266);
            lblSpace.Size = new Size(470, 22);
            pageLocation.Controls.Add(lblSpace);

            // Page 2: Installing
            pageInstalling = CreateHeaderPage(
                "Đang cài đặt VN Launcher",
                "Vui lòng chờ trong khi VN Launcher đang được cài đặt lên máy tính của bạn."
            );

            lblProgressStatus = new Label();
            lblProgressStatus.Text = "Đang chuẩn bị cài đặt...";
            lblProgressStatus.Location = new Point(24, 76);
            lblProgressStatus.Size = new Size(468, 20);
            pageInstalling.Controls.Add(lblProgressStatus);

            progressBar = new ProgressBar();
            progressBar.Location = new Point(24, 100);
            progressBar.Size = new Size(468, 22);
            progressBar.Minimum = 0;
            progressBar.Maximum = 100;
            progressBar.Value = 0;
            pageInstalling.Controls.Add(progressBar);

            lstLog = new ListBox();
            lstLog.Location = new Point(24, 132);
            lstLog.Size = new Size(468, 168);
            lstLog.Font = new Font("Consolas", 8.5f);
            pageInstalling.Controls.Add(lstLog);

            // Page 3: Finish
            pageFinish = CreateSidebarPage(
                "Hoàn tất cài đặt VN Launcher",
                "Trình cài đặt đã cài đặt xong VN Launcher " + GetAppVersion() + " lên máy tính của bạn.\r\n\r\n" +
                "Bạn có thể mở ứng dụng bất cứ lúc nào từ biểu tượng ngoài Desktop hoặc gõ \"VN Launcher\" trong thanh tìm kiếm Windows (Start Menu).\r\n\r\n" +
                "Nhấn \"Hoàn tất\" để đóng trình cài đặt.",
                true
            );

            this.Controls.Add(pageWelcome);
            this.Controls.Add(pageLocation);
            this.Controls.Add(pageInstalling);
            this.Controls.Add(pageFinish);

            ShowPage(0);
        }

        private Panel CreateSidebarPage(string title, string body, bool isFinish)
        {
            Panel p = new Panel();
            p.Location = new Point(0, 0);
            p.Size = new Size(520, 325);
            p.BackColor = Color.White;

            Panel sidebar = new Panel();
            sidebar.Location = new Point(0, 0);
            sidebar.Size = new Size(164, 325);
            sidebar.Paint += (s, e) =>
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                using (LinearGradientBrush br = new LinearGradientBrush(
                    sidebar.ClientRectangle,
                    Color.FromArgb(16, 110, 52),
                    Color.FromArgb(14, 62, 32),
                    LinearGradientMode.Vertical))
                {
                    e.Graphics.FillRectangle(br, sidebar.ClientRectangle);
                }
                DrawVnBadge(e.Graphics, 42, 34, 80);
                using (Font f = new Font("Segoe UI", 10.5f, FontStyle.Bold))
                using (SolidBrush sb = new SolidBrush(Color.FromArgb(220, 252, 231)))
                {
                    StringFormat sf = new StringFormat { Alignment = StringAlignment.Center };
                    e.Graphics.DrawString("VN LAUNCHER", f, sb, new RectangleF(0, 126, 164, 24), sf);
                }
                using (Font f2 = new Font("Segoe UI", 8.5f, FontStyle.Regular))
                using (SolidBrush sb2 = new SolidBrush(Color.FromArgb(134, 239, 172)))
                {
                    StringFormat sf = new StringFormat { Alignment = StringAlignment.Center };
                    e.Graphics.DrawString("Version " + GetAppVersion() + " · Rust Edition", f2, sb2, new RectangleF(0, 148, 164, 20), sf);
                }
            };
            p.Controls.Add(sidebar);

            Label lblTitle = new Label();
            lblTitle.Text = title;
            lblTitle.Font = new Font("Segoe UI", 13.0f, FontStyle.Bold);
            lblTitle.ForeColor = Color.FromArgb(17, 38, 29);
            lblTitle.Location = new Point(186, 22);
            lblTitle.Size = new Size(314, 52);
            p.Controls.Add(lblTitle);

            Label lblBody = new Label();
            lblBody.Text = body;
            lblBody.Location = new Point(186, 82);
            lblBody.Size = new Size(314, 165);
            p.Controls.Add(lblBody);

            if (isFinish)
            {
                chkLaunchNow = new CheckBox();
                chkLaunchNow.Text = "Khởi chạy VN Launcher ngay bây giờ";
                chkLaunchNow.Font = new Font("Segoe UI", 9.5f, FontStyle.Bold);
                chkLaunchNow.ForeColor = Color.FromArgb(21, 128, 61);
                chkLaunchNow.Checked = true;
                chkLaunchNow.Location = new Point(188, 255);
                chkLaunchNow.Size = new Size(300, 26);
                p.Controls.Add(chkLaunchNow);
            }

            return p;
        }

        private Panel CreateHeaderPage(string title, string subtitle)
        {
            Panel p = new Panel();
            p.Location = new Point(0, 0);
            p.Size = new Size(520, 325);
            p.BackColor = Color.FromArgb(245, 247, 246);

            Panel header = new Panel();
            header.Location = new Point(0, 0);
            header.Size = new Size(520, 60);
            header.BackColor = Color.White;
            header.Paint += (s, e) =>
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                e.Graphics.DrawLine(new Pen(Color.FromArgb(215, 225, 218)), 0, 59, 520, 59);
                DrawVnBadge(e.Graphics, 462, 10, 40);
            };

            Label lblTitle = new Label();
            lblTitle.Text = title;
            lblTitle.Font = new Font("Segoe UI", 10.0f, FontStyle.Bold);
            lblTitle.ForeColor = Color.FromArgb(17, 38, 29);
            lblTitle.Location = new Point(18, 10);
            lblTitle.Size = new Size(430, 20);
            header.Controls.Add(lblTitle);

            Label lblSub = new Label();
            lblSub.Text = subtitle;
            lblSub.Location = new Point(30, 31);
            lblSub.Size = new Size(420, 20);
            lblSub.ForeColor = Color.FromArgb(80, 96, 88);
            header.Controls.Add(lblSub);

            p.Controls.Add(header);
            return p;
        }

        private static void DrawVnBadge(Graphics g, int x, int y, int size)
        {
            Rectangle rect = new Rectangle(x, y, size, size);
            using (GraphicsPath path = RoundedRect(rect, size / 4))
            using (LinearGradientBrush bg = new LinearGradientBrush(rect, Color.FromArgb(34, 197, 94), Color.FromArgb(20, 83, 45), LinearGradientMode.Vertical))
            using (Pen borderPen = new Pen(Color.FromArgb(134, 239, 172), Math.Max(1.5f, size / 24f)))
            {
                g.FillPath(bg, path);
                g.DrawPath(borderPen, path);
            }
            using (Font f = new Font("Segoe UI", size * 0.38f, FontStyle.Bold, GraphicsUnit.Pixel))
            using (SolidBrush sb = new SolidBrush(Color.White))
            {
                StringFormat sf = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center };
                g.DrawString("VN", f, sb, new RectangleF(x, y + 1, size, size), sf);
            }
        }

        private static GraphicsPath RoundedRect(Rectangle b, int r)
        {
            int d = r * 2;
            GraphicsPath path = new GraphicsPath();
            path.AddArc(b.X, b.Y, d, d, 180, 90);
            path.AddArc(b.Right - d, b.Y, d, d, 270, 90);
            path.AddArc(b.Right - d, b.Bottom - d, d, d, 0, 90);
            path.AddArc(b.X, b.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        private void ShowPage(int idx)
        {
            pageIndex = idx;
            pageWelcome.Visible = (idx == 0);
            pageLocation.Visible = (idx == 1);
            pageInstalling.Visible = (idx == 2);
            pageFinish.Visible = (idx == 3);

            if (idx == 0)
            {
                btnBack.Enabled = false;
                btnNext.Text = "Tiếp tục >";
                btnNext.Enabled = true;
                btnCancel.Enabled = true;
            }
            else if (idx == 1)
            {
                btnBack.Enabled = true;
                btnNext.Text = "Cài đặt";
                btnNext.Enabled = true;
                btnCancel.Enabled = true;
            }
            else if (idx == 2)
            {
                btnBack.Enabled = false;
                btnNext.Enabled = false;
                btnCancel.Enabled = false;
            }
            else if (idx == 3)
            {
                btnBack.Enabled = false;
                btnNext.Text = "Hoàn tất";
                btnNext.Enabled = true;
                btnCancel.Visible = false;
                btnNext.Location = new Point(418, 13);
            }
        }

        private void OnNextClicked(object sender, EventArgs e)
        {
            if (pageIndex == 0)
            {
                ShowPage(1);
            }
            else if (pageIndex == 1)
            {
                ShowPage(2);
                Thread t = new Thread(RunInstallation);
                t.IsBackground = true;
                t.Start();
            }
            else if (pageIndex == 3)
            {
                if (chkLaunchNow != null && chkLaunchNow.Checked && File.Exists(installedExePath))
                {
                    try
                    {
                        ProcessStartInfo psi = new ProcessStartInfo(installedExePath);
                        psi.WorkingDirectory = Path.GetDirectoryName(installedExePath);
                        Process.Start(psi);
                    }
                    catch { }
                }
                this.Close();
            }
        }

        private void LogStep(int pct, string status, string logLine)
        {
            if (this.InvokeRequired)
            {
                this.Invoke(new Action(() => LogStep(pct, status, logLine)));
                return;
            }
            progressBar.Value = Math.Min(100, Math.Max(0, pct));
            lblProgressStatus.Text = status;
            if (!string.IsNullOrEmpty(logLine))
            {
                lstLog.Items.Add(logLine);
                lstLog.TopIndex = lstLog.Items.Count - 1;
            }
        }

        private static string GetAppVersion()
        {
            Assembly assembly = Assembly.GetExecutingAssembly();
            object[] informational = assembly.GetCustomAttributes(
                typeof(AssemblyInformationalVersionAttribute), false);
            if (informational != null && informational.Length > 0)
            {
                string exactVersion = ((AssemblyInformationalVersionAttribute)informational[0]).InformationalVersion;
                if (!String.IsNullOrWhiteSpace(exactVersion)) return exactVersion;
            }

            Version version = assembly.GetName().Version;
            if (version == null) return "0.0.0";
            return version.ToString(3);
        }

        private static bool PathsEqual(string left, string right)
        {
            if (String.IsNullOrWhiteSpace(left) || String.IsNullOrWhiteSpace(right)) return false;
            try
            {
                return String.Equals(Path.GetFullPath(left), Path.GetFullPath(right), StringComparison.OrdinalIgnoreCase);
            }
            catch { return false; }
        }

        // Only request a graceful close from processes whose executable path is
        // exactly the destination being updated. Other VN Launcher copies remain untouched.
        private static void StopProcessesForExecutable(string targetExe)
        {
            List<Process> matching = new List<Process>();
            foreach (Process process in Process.GetProcesses())
            {
                bool isTarget = false;
                try
                {
                    string processPath = process.MainModule.FileName;
                    isTarget = PathsEqual(processPath, targetExe);
                }
                catch { }

                if (isTarget) matching.Add(process);
                else process.Dispose();
            }

            foreach (Process process in matching)
            {
                try { process.CloseMainWindow(); }
                catch { }
            }

            DateTime deadline = DateTime.UtcNow.AddSeconds(15);
            while (DateTime.UtcNow < deadline)
            {
                bool anyAlive = false;
                foreach (Process process in matching)
                {
                    try
                    {
                        process.Refresh();
                        if (!process.HasExited) anyAlive = true;
                    }
                    catch { }
                }
                if (!anyAlive) break;
                Thread.Sleep(200);
            }

            List<int> stillRunning = new List<int>();
            foreach (Process process in matching)
            {
                try
                {
                    process.Refresh();
                    if (!process.HasExited && PathsEqual(process.MainModule.FileName, targetExe))
                        stillRunning.Add(process.Id);
                }
                catch { }
                finally { process.Dispose(); }
            }

            if (stillRunning.Count > 0)
            {
                throw new Exception(
                    "VN Launcher đang chạy tại đúng thư mục đích và chưa tự đóng. Hãy đóng ứng dụng đó rồi thử lại. PID: " +
                    String.Join(", ", stillRunning.ToArray())
                );
            }
        }

        private sealed class DeploymentFile
        {
            public string TargetPath;
            public string BackupPath;
            public bool Existed;
        }

        private sealed class DeploymentTransaction
        {
            private readonly string stageDirectory;
            private readonly List<DeploymentFile> files = new List<DeploymentFile>();

            public DeploymentTransaction(string stageDir) { stageDirectory = stageDir; }
            public void Add(DeploymentFile file) { files.Add(file); }

            public void TrackFileForRollback(string targetPath, string backupName)
            {
                bool existed = File.Exists(targetPath);
                string backupPath = Path.Combine(stageDirectory, "backup", backupName);
                if (existed)
                {
                    using (FileStream input = new FileStream(targetPath, FileMode.Open, FileAccess.Read, FileShare.Read))
                    using (FileStream output = new FileStream(backupPath, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                    {
                        input.CopyTo(output);
                        output.Flush(true);
                    }
                }
                files.Add(new DeploymentFile
                {
                    TargetPath = targetPath,
                    BackupPath = backupPath,
                    Existed = existed
                });
            }

            public void Rollback()
            {
                List<string> errors = new List<string>();
                for (int i = files.Count - 1; i >= 0; i--)
                {
                    DeploymentFile item = files[i];
                    try
                    {
                        if (item.Existed)
                        {
                            if (!File.Exists(item.BackupPath))
                                throw new FileNotFoundException("Không tìm thấy backup để khôi phục.", item.BackupPath);

                            string targetDirectory = Path.GetDirectoryName(item.TargetPath);
                            if (String.IsNullOrEmpty(targetDirectory))
                                throw new Exception("Không xác định được thư mục khôi phục.");
                            string restorePath = Path.Combine(
                                targetDirectory,
                                ".vn-launcher-restore-" + Guid.NewGuid().ToString("N") + "-" + Path.GetFileName(item.TargetPath));
                            string failedPath = Path.Combine(
                                targetDirectory,
                                ".vn-launcher-failed-" + Guid.NewGuid().ToString("N") + "-" + Path.GetFileName(item.TargetPath));
                            File.Copy(item.BackupPath, restorePath, true);
                            if (File.Exists(item.TargetPath))
                            {
                                File.Replace(restorePath, item.TargetPath, failedPath, true);
                                if (File.Exists(failedPath)) File.Delete(failedPath);
                            }
                            else
                            {
                                File.Move(restorePath, item.TargetPath);
                            }
                        }
                        else if (File.Exists(item.TargetPath))
                        {
                            File.Delete(item.TargetPath);
                        }
                    }
                    catch (Exception ex)
                    {
                        errors.Add(Path.GetFileName(item.TargetPath) + ": " + ex.Message);
                    }
                }

                if (errors.Count > 0)
                {
                    throw new Exception(
                        "Rollback chưa hoàn tất; backup vẫn được giữ tại " + stageDirectory + ". " +
                        String.Join("; ", errors.ToArray())
                    );
                }
                try { if (Directory.Exists(stageDirectory)) Directory.Delete(stageDirectory, true); }
                catch { }
            }

            public void Commit()
            {
                // Backups are removed only after deployment, registration and (for
                // silent updates) the new executable's startup check have succeeded.
                try { if (Directory.Exists(stageDirectory)) Directory.Delete(stageDirectory, true); }
                catch { }
            }
        }

        private static DeploymentTransaction StageAndDeployEmbeddedFiles(string targetDir)
        {
            string stageDir = Path.Combine(targetDir, ".vn-launcher-stage-" + Guid.NewGuid().ToString("N"));
            string payloadDir = Path.Combine(stageDir, "payload");
            string backupDir = Path.Combine(stageDir, "backup");
            Directory.CreateDirectory(payloadDir);
            Directory.CreateDirectory(backupDir);
            DeploymentTransaction transaction = new DeploymentTransaction(stageDir);

            try
            {
                using (Stream resource = Assembly.GetExecutingAssembly().GetManifestResourceStream("VNLauncher.exe"))
                {
                    if (resource == null) throw new Exception("Không tìm thấy gói ứng dụng VNLauncher.exe trong installer.");
                    string stagedExe = Path.Combine(payloadDir, "VN Launcher.exe");
                    using (FileStream output = new FileStream(stagedExe, FileMode.CreateNew, FileAccess.Write))
                    {
                        resource.CopyTo(output);
                        output.Flush(true);
                    }
                    if (new FileInfo(stagedExe).Length < 1024)
                        throw new Exception("Executable nhúng quá nhỏ hoặc không hợp lệ.");
                }

                using (Stream dllResource = Assembly.GetExecutingAssembly().GetManifestResourceStream("WebView2Loader.dll"))
                {
                    if (dllResource != null)
                    {
                        string stagedDll = Path.Combine(payloadDir, "WebView2Loader.dll");
                        using (FileStream output = new FileStream(stagedDll, FileMode.CreateNew, FileAccess.Write))
                        {
                            dllResource.CopyTo(output);
                            output.Flush(true);
                        }
                    }
                }

                string[] payloadNames = new string[] { "VN Launcher.exe", "WebView2Loader.dll" };
                foreach (string name in payloadNames)
                {
                    string stagedPath = Path.Combine(payloadDir, name);
                    if (!File.Exists(stagedPath)) continue;

                    string targetPath = Path.Combine(targetDir, name);
                    bool existed = File.Exists(targetPath);
                    string backupPath = Path.Combine(backupDir, name);
                    if (existed)
                    {
                        File.Replace(stagedPath, targetPath, backupPath, true);
                    }
                    else
                    {
                        File.Move(stagedPath, targetPath);
                    }
                    transaction.Add(new DeploymentFile
                    {
                        TargetPath = targetPath,
                        BackupPath = backupPath,
                        Existed = existed
                    });
                }

                return transaction;
            }
            catch (Exception ex)
            {
                try { transaction.Rollback(); }
                catch (Exception rollbackError)
                {
                    throw new Exception(ex.Message + " | " + rollbackError.Message);
                }
                throw;
            }
        }

        private sealed class RegistryValueSnapshot
        {
            public string Name;
            public object Value;
            public RegistryValueKind Kind;
        }

        private sealed class RegistryKeySnapshot
        {
            public string Path;
            public bool Existed;
            public List<RegistryValueSnapshot> Values = new List<RegistryValueSnapshot>();
        }

        private sealed class RegistrationSnapshot
        {
            public List<RegistryKeySnapshot> Keys = new List<RegistryKeySnapshot>();
        }

        private static RegistryKeySnapshot CaptureRegistryKey(string path)
        {
            RegistryKeySnapshot snapshot = new RegistryKeySnapshot();
            snapshot.Path = path;
            using (RegistryKey key = Registry.CurrentUser.OpenSubKey(path, false))
            {
                if (key == null) return snapshot;
                snapshot.Existed = true;
                foreach (string name in key.GetValueNames())
                {
                    snapshot.Values.Add(new RegistryValueSnapshot
                    {
                        Name = name,
                        Value = key.GetValue(name, null, RegistryValueOptions.DoNotExpandEnvironmentNames),
                        Kind = key.GetValueKind(name)
                    });
                }
            }
            return snapshot;
        }

        private static RegistrationSnapshot CaptureRegistrationSnapshot()
        {
            RegistrationSnapshot snapshot = new RegistrationSnapshot();
            snapshot.Keys.Add(CaptureRegistryKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\VNLauncher"));
            snapshot.Keys.Add(CaptureRegistryKey(@"Software\Microsoft\Windows\CurrentVersion\App Paths\VN Launcher.exe"));
            snapshot.Keys.Add(CaptureRegistryKey(@"Software\Microsoft\Windows\CurrentVersion\App Paths\vn-launcher.exe"));
            return snapshot;
        }

        private static void RestoreRegistrationSnapshot(RegistrationSnapshot snapshot)
        {
            if (snapshot == null) return;
            List<string> errors = new List<string>();
            foreach (RegistryKeySnapshot saved in snapshot.Keys)
            {
                try
                {
                    if (!saved.Existed)
                    {
                        Registry.CurrentUser.DeleteSubKeyTree(saved.Path, false);
                        continue;
                    }

                    using (RegistryKey key = Registry.CurrentUser.CreateSubKey(saved.Path))
                    {
                        if (key == null) throw new Exception("Không mở được Registry key " + saved.Path);
                        foreach (string currentName in key.GetValueNames())
                            key.DeleteValue(currentName, false);
                        foreach (RegistryValueSnapshot value in saved.Values)
                            key.SetValue(value.Name, value.Value, value.Kind);
                    }
                }
                catch (Exception ex)
                {
                    errors.Add(saved.Path + ": " + ex.Message);
                }
            }
            if (errors.Count > 0)
                throw new Exception("Không khôi phục đầy đủ Registry: " + String.Join("; ", errors.ToArray()));
        }

        private static void RegisterInstalledApp(string targetDir, string targetExe)
        {
            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Uninstall\VNLauncher"))
            {
                if (key == null) throw new Exception("Không tạo được Registry Uninstall VNLauncher.");
                key.SetValue("DisplayName", "VN Launcher");
                key.SetValue("DisplayIcon", targetExe + ",0");
                key.SetValue("DisplayVersion", GetAppVersion());
                key.SetValue("Publisher", "zú");
                key.SetValue("InstallLocation", targetDir);
                key.SetValue("UninstallString", "\"" + targetExe + "\" --uninstall");
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
            }

            foreach (string appName in new string[] { "VN Launcher.exe", "vn-launcher.exe" })
            {
                using (RegistryKey key = Registry.CurrentUser.CreateSubKey(
                    @"Software\Microsoft\Windows\CurrentVersion\App Paths\" + appName))
                {
                    if (key == null) throw new Exception("Không đăng ký được App Paths: " + appName);
                    key.SetValue("", targetExe);
                    key.SetValue("Path", targetDir);
                }
            }
        }

        private static void ScheduleDeleteUpdateInstaller()
        {
            try
            {
                string installerPath = Assembly.GetExecutingAssembly().Location;
                ProcessStartInfo info = new ProcessStartInfo("powershell");
                info.Arguments = "-NoProfile -NonInteractive -WindowStyle Hidden -Command \"$p=[int]$env:VN_SETUP_PID; while (Get-Process -Id $p -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 250 }; $f=$env:VN_SETUP_FILE; if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }; $d=Split-Path -Parent $f; if ((Test-Path -LiteralPath $d) -and -not (Get-ChildItem -LiteralPath $d -Force)) { Remove-Item -LiteralPath $d -Force }\"";
                info.UseShellExecute = false;
                info.CreateNoWindow = true;
                info.EnvironmentVariables["VN_SETUP_PID"] = Process.GetCurrentProcess().Id.ToString();
                info.EnvironmentVariables["VN_SETUP_FILE"] = installerPath;
                Process.Start(info);
            }
            catch { }
        }

        private void RunInstallation()
        {
            DeploymentTransaction deployment = null;
            RegistrationSnapshot previousRegistration = null;
            try
            {
                previousRegistration = CaptureRegistrationSnapshot();
                string targetDir = Path.GetFullPath(txtInstallDir.Text.Trim());
                bool makeDesktop = chkDesktop.Checked;
                bool makeStart = chkStartMenu.Checked;
                string targetExe = Path.Combine(targetDir, "VN Launcher.exe");

                LogStep(10, "Đang tạo thư mục cài đặt...", "Tạo thư mục: " + targetDir);
                Directory.CreateDirectory(targetDir);
                StopProcessesForExecutable(targetExe);

                LogStep(35, "Đang triển khai ứng dụng theo cơ chế staging...", "Backup và thay thế có rollback: " + targetExe);
                deployment = StageAndDeployEmbeddedFiles(targetDir);
                Thread.Sleep(200);

                LogStep(60, "Đang cấu hình thư mục dữ liệu trong AppData...", "Lưu cấu hình: %APPDATA%\\VNLauncher\\vn_launcher_config.json");
                string cfgDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "VNLauncher");
                Directory.CreateDirectory(cfgDir);
                string cfgFile = Path.Combine(cfgDir, "vn_launcher_config.json");
                string defaultAppDataDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), ".vn_launcher");
                string customDirEscaped = (String.Equals(Path.GetFullPath(targetDir), Path.GetFullPath(defaultAppDataDir), StringComparison.OrdinalIgnoreCase))
                    ? ""
                    : targetDir.Replace("\\", "\\\\");

                if (!File.Exists(cfgFile))
                {
                    string initJson = "{\n  \"config_version\": 2,\n  \"username\": \"\",\n  \"portable_mode\": false,\n  \"custom_data_dir\": \"" + customDirEscaped + "\",\n  \"custom_java_path\": \"\",\n  \"selected_instance_id\": \"\",\n  \"instances\": [],\n  \"saved_servers\": [],\n  \"minimize_on_play\": false,\n  \"show_snapshots\": false,\n  \"ms_client_id\": \"\"\n}";
                    File.WriteAllText(cfgFile, initJson);
                }

                if (makeStart)
                {
                    string startLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Windows\Start Menu\Programs\VN Launcher.lnk");
                    LogStep(75, "Đang tạo lối tắt trong Start Menu...", "Tạo lối tắt Start Menu: " + startLnk);
                    deployment.TrackFileForRollback(startLnk, "start-menu-shortcut.lnk");
                    CreateShortcut(startLnk, targetExe, targetDir);
                }

                if (makeDesktop)
                {
                    string deskLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "VN Launcher.lnk");
                    LogStep(85, "Đang tạo lối tắt ngoài Desktop...", "Tạo lối tắt Desktop: " + deskLnk);
                    deployment.TrackFileForRollback(deskLnk, "desktop-shortcut.lnk");
                    CreateShortcut(deskLnk, targetExe, targetDir);
                }

                LogStep(95, "Đang đăng ký ứng dụng với Windows...", "Đăng ký version " + GetAppVersion() + " trong Registry.");
                RegisterInstalledApp(targetDir, targetExe);

                deployment.Commit();
                deployment = null;
                installedExePath = targetExe;
                LogStep(100, "Đã cài đặt hoàn tất!", "✓ VN Launcher " + GetAppVersion() + " đã được cài đặt.");
                Thread.Sleep(250);
                this.Invoke(new Action(() => ShowPage(3)));
            }
            catch (Exception ex)
            {
                string message = ex.Message;
                if (deployment != null)
                {
                    try { deployment.Rollback(); }
                    catch (Exception rollbackError) { message += "\r\nRollback: " + rollbackError.Message; }
                }
                try { RestoreRegistrationSnapshot(previousRegistration); }
                catch (Exception registryError) { message += "\r\nRegistry rollback: " + registryError.Message; }
                this.Invoke(new Action(() =>
                {
                    MessageBox.Show(this, "Lỗi cài đặt: " + message, "VN Launcher Setup", MessageBoxButtons.OK, MessageBoxIcon.Error);
                    ShowPage(1);
                }));
            }
        }

        private static void CreateShortcut(string lnkPath, string targetExe, string workDir)
        {
            Type t = Type.GetTypeFromProgID("WScript.Shell");
            if (t == null) return;
            dynamic shell = Activator.CreateInstance(t);
            dynamic sc = shell.CreateShortcut(lnkPath);
            sc.TargetPath = targetExe;
            sc.WorkingDirectory = workDir;
            sc.IconLocation = targetExe + ",0";
            sc.Description = "VN Launcher - Minecraft: Java Edition Launcher";
            sc.Save();
        }

        private static bool IsExecutableRunningAtPath(string targetExe)
        {
            foreach (Process process in Process.GetProcesses())
            {
                try
                {
                    if (!process.HasExited && PathsEqual(process.MainModule.FileName, targetExe))
                        return true;
                }
                catch { }
                finally { process.Dispose(); }
            }
            return false;
        }

        private static void TryRestartInstalledExecutable(string targetDir)
        {
            try
            {
                if (String.IsNullOrWhiteSpace(targetDir)) return;
                string fullDir = Path.GetFullPath(targetDir);
                string targetExe = Path.Combine(fullDir, "VN Launcher.exe");
                if (!File.Exists(targetExe) || IsExecutableRunningAtPath(targetExe)) return;
                ProcessStartInfo info = new ProcessStartInfo(targetExe);
                info.WorkingDirectory = fullDir;
                info.UseShellExecute = true;
                Process.Start(info);
            }
            catch { }
        }

        private static void SilentUpdate(string targetDir)
        {
            DeploymentTransaction deployment = null;
            RegistrationSnapshot previousRegistration = null;
            try
            {
                previousRegistration = CaptureRegistrationSnapshot();
                if (String.IsNullOrWhiteSpace(targetDir))
                {
                    targetDir = Path.Combine(
                        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
                        ".vn_launcher"
                    );
                }
                targetDir = Path.GetFullPath(targetDir);
                Directory.CreateDirectory(targetDir);
                string targetExe = Path.Combine(targetDir, "VN Launcher.exe");

                StopProcessesForExecutable(targetExe);
                deployment = StageAndDeployEmbeddedFiles(targetDir);
                RegisterInstalledApp(targetDir, targetExe);

                ProcessStartInfo startInfo = new ProcessStartInfo(targetExe);
                startInfo.WorkingDirectory = targetDir;
                startInfo.UseShellExecute = true;
                Process launched = Process.Start(startInfo);
                if (launched == null)
                    throw new Exception("Windows không khởi chạy được VN Launcher mới.");

                // A short startup check catches immediate launch failures while
                // the previous executable is still safely available in backup.
                Thread.Sleep(1800);
                launched.Refresh();
                if (launched.HasExited)
                    throw new Exception("VN Launcher mới thoát ngay sau khi khởi chạy; bản cũ sẽ được khôi phục.");

                deployment.Commit();
                deployment = null;
                ScheduleDeleteUpdateInstaller();
            }
            catch (Exception ex)
            {
                string message = ex.Message;
                bool filesRestored = deployment == null;
                if (deployment != null)
                {
                    try
                    {
                        deployment.Rollback();
                        filesRestored = true;
                    }
                    catch (Exception rollbackError)
                    {
                        message += " | " + rollbackError.Message;
                        filesRestored = false;
                    }
                }
                try { RestoreRegistrationSnapshot(previousRegistration); }
                catch (Exception registryError) { message += " | Registry rollback: " + registryError.Message; }
                if (filesRestored) TryRestartInstalledExecutable(targetDir);
                else message += " | Không tự khởi chạy lại vì rollback file chưa hoàn tất; backup cần được phục hồi thủ công.";
                MessageBox.Show("Lỗi cập nhật VN Launcher: " + message, "VN Launcher Update", MessageBoxButtons.OK, MessageBoxIcon.Error);
                Environment.ExitCode = 1;
            }
        }

        [STAThread]
        public static void Main(string[] args)
        {
            if (args != null && args.Length > 0 && args[0].Equals("/silent", StringComparison.OrdinalIgnoreCase))
            {
                string dir = args.Length > 1 ? args[1] : "";
                SilentUpdate(dir);
                return;
            }
            try { SetProcessDPIAware(); } catch { }
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new SetupWizard());
        }
    }
}
