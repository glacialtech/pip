// Glacial bootstrapper - a self-contained WPF app (no PowerShell). Compiled to
// Glacial-Setup.exe with the built-in .NET Framework csc.exe (see build.ps1).
// UI markup lives in the embedded setup.xaml; mascot faces are embedded PNGs.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Ellipse = System.Windows.Shapes.Ellipse;
using Microsoft.Win32;

namespace GlacialSetup
{
    public static class Program
    {
        static string Dir, Root, Exe, UserData, DeskLnk, MenuLnk;
        static Window win;
        static Image pillMascot, heroMascot;
        static Ellipse dotNode, dotPython, dotOllama, dotBuilt;
        static Button btnInstall, btnRepair, btnUninstall, btnRemoveAll, btnKeep, btnCancel, btnLaunch, btnClose;
        static TextBlock primaryLabel, statusText, logText, bannerText, footNote;
        static Border confirm, banner, progressTrack, fill;
        static StackPanel progressPanel;
        static ScrollViewer logScroll;
        static Grid dragBar;
        static TranslateTransform heroXform;
        static readonly Dictionary<string, BitmapImage> Faces = new Dictionary<string, BitmapImage>();

        static volatile bool busy = false;
        static bool firstStatus = true;
        static string cur = "";

        [STAThread]
        static void Main()
        {
            Dir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
            Root = Directory.GetParent(Dir).FullName;
            Exe = Path.Combine(Root, @"dist\Glacial-win32-x64\Glacial.exe");
            UserData = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "glacial");
            DeskLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Glacial.lnk");
            MenuLnk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), @"Microsoft\Windows\Start Menu\Programs\Glacial.lnk");

            var app = new Application();
            var asm = Assembly.GetExecutingAssembly();
            using (var s = asm.GetManifestResourceStream("setup.xaml"))
                win = (Window)XamlReader.Load(s);

            Bind();
            LoadFaces();
            if (Faces.ContainsKey("neutral") && Faces["neutral"] != null)
            {
                pillMascot.Source = Faces["neutral"];
                heroMascot.Source = Faces["neutral"];
                win.Icon = Faces["neutral"];
            }
            heroXform = new TranslateTransform();
            heroMascot.RenderTransform = heroXform;
            WireEvents();

            win.Loaded += delegate
            {
                win.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, new Duration(TimeSpan.FromMilliseconds(180))));
                StartAction("Status", false);
            };
            app.Run(win);
        }

        static T F<T>(string n) where T : class { return win.FindName(n) as T; }

        static void Bind()
        {
            pillMascot = F<Image>("PillMascot"); heroMascot = F<Image>("HeroMascot");
            dotNode = F<Ellipse>("DotNode"); dotPython = F<Ellipse>("DotPython"); dotOllama = F<Ellipse>("DotOllama"); dotBuilt = F<Ellipse>("DotBuilt");
            btnInstall = F<Button>("BtnInstall"); btnRepair = F<Button>("BtnRepair"); btnUninstall = F<Button>("BtnUninstall");
            btnRemoveAll = F<Button>("BtnRemoveAll"); btnKeep = F<Button>("BtnKeep"); btnCancel = F<Button>("BtnCancel");
            btnLaunch = F<Button>("BtnLaunch"); btnClose = F<Button>("Close");
            primaryLabel = F<TextBlock>("PrimaryLabel"); statusText = F<TextBlock>("Status"); logText = F<TextBlock>("Log");
            bannerText = F<TextBlock>("BannerText"); footNote = F<TextBlock>("FootNote");
            confirm = F<Border>("Confirm"); banner = F<Border>("Banner"); progressTrack = F<Border>("ProgressTrack"); fill = F<Border>("Fill");
            progressPanel = F<StackPanel>("Progress"); logScroll = F<ScrollViewer>("LogScroll"); dragBar = F<Grid>("DragBar");
        }

        static void LoadFaces()
        {
            var asm = Assembly.GetExecutingAssembly();
            foreach (var n in new[] { "neutral", "curious", "attentive", "proud", "happy", "sad" })
            {
                try
                {
                    using (var st = asm.GetManifestResourceStream(n + ".png"))
                    {
                        if (st == null) { Faces[n] = null; continue; }
                        var b = new BitmapImage();
                        b.BeginInit(); b.CacheOption = BitmapCacheOption.OnLoad; b.StreamSource = st; b.EndInit(); b.Freeze();
                        Faces[n] = b;
                    }
                }
                catch { Faces[n] = null; }
            }
        }

        static void WireEvents()
        {
            dragBar.MouseLeftButtonDown += delegate { try { win.DragMove(); } catch { } };
            btnClose.Click += delegate { win.Close(); };
            btnInstall.Click += delegate { StartAction("Install", false); };
            btnRepair.Click += delegate { StartAction("Repair", false); };
            btnUninstall.Click += delegate { confirm.Visibility = Visibility.Visible; };
            btnCancel.Click += delegate { confirm.Visibility = Visibility.Collapsed; };
            btnRemoveAll.Click += delegate { confirm.Visibility = Visibility.Collapsed; StartAction("Uninstall", false); };
            btnKeep.Click += delegate { confirm.Visibility = Visibility.Collapsed; StartAction("Uninstall", true); };
            btnLaunch.Click += delegate { try { Process.Start(Exe); } catch { } win.Close(); };
        }

        // ---- UI marshalling ----
        static void UI(Action a) { win.Dispatcher.Invoke(a); }
        static void UIa(Action a) { win.Dispatcher.BeginInvoke(a); }
        static Brush Br(string hex) { return (Brush)new BrushConverter().ConvertFromString(hex); }

        static void Log(string t) { UIa(delegate { logText.Text = string.IsNullOrEmpty(logText.Text) ? t : logText.Text + "\n" + t; logScroll.ScrollToEnd(); }); }
        static void Status(string t) { UIa(delegate { statusText.Text = t; }); }
        static void Prog(int n) { UIa(delegate { SetProgress(n); }); }

        static void SetDot(Ellipse d, bool ok, bool optional) { d.Fill = Br(ok ? "#35C759" : (optional ? "#FFD34E" : "#FF5F57")); }
        static void SetButtons(bool on) { btnInstall.IsEnabled = on; btnRepair.IsEnabled = on; btnUninstall.IsEnabled = on; }
        static void SetFace(string name) { if (Faces.ContainsKey(name) && Faces[name] != null) heroMascot.Source = Faces[name]; }

        static void StartBob()
        {
            var a = new DoubleAnimation(0, -3, new Duration(TimeSpan.FromMilliseconds(1500)));
            a.AutoReverse = true; a.RepeatBehavior = RepeatBehavior.Forever; a.EasingFunction = new SineEase();
            heroXform.BeginAnimation(TranslateTransform.YProperty, a);
        }
        static void StopBob() { heroXform.BeginAnimation(TranslateTransform.YProperty, null); heroXform.Y = 0; }

        static void SetProgress(int n)
        {
            double tw = progressTrack.ActualWidth; if (tw <= 0) tw = 416;
            double target = Math.Max(0, Math.Min(100, n)) / 100.0 * tw;
            fill.BeginAnimation(FrameworkElement.WidthProperty, new DoubleAnimation(target, new Duration(TimeSpan.FromMilliseconds(300))));
        }

        static void ApplyState(bool node, bool py, bool ol, bool built, bool installed)
        {
            SetDot(dotNode, node, false); SetDot(dotPython, py, true); SetDot(dotOllama, ol, true); SetDot(dotBuilt, built, false);
            btnInstall.IsEnabled = node;
            primaryLabel.Text = built ? "Reinstall" : "Set up Glacial";
            btnRepair.IsEnabled = node && built;
            btnUninstall.IsEnabled = installed;
            footNote.Text = node
                ? "Lightweight bootstrapper. Installs dependencies, builds Glacial, and creates shortcuts. No admin, no telemetry."
                : "Node.js is required. Install the LTS from nodejs.org/en/download, then reopen this setup.";
        }

        static void FinishStatus()
        {
            busy = false;
            if (firstStatus) { firstStatus = false; if (banner.Visibility != Visibility.Visible) { SetFace("neutral"); StopBob(); } }
        }

        static void FinishResult(bool ok, string msg)
        {
            busy = false; StopBob();
            banner.Visibility = Visibility.Visible;
            if (ok)
            {
                SetProgress(100);
                banner.Background = Br("#1F35C759"); banner.BorderBrush = Br("#5935C759"); bannerText.Foreground = Br("#9FF0B5");
                if (cur == "Uninstall") { bannerText.Text = msg + ". You can close this window."; btnLaunch.Visibility = Visibility.Collapsed; SetFace("neutral"); }
                else { bannerText.Text = msg + ". Glacial is ready."; btnLaunch.Visibility = Visibility.Visible; SetFace("proud"); }
            }
            else
            {
                banner.Background = Br("#1FFF5F57"); banner.BorderBrush = Br("#59FF5F57"); bannerText.Foreground = Br("#FFB3AD");
                bannerText.Text = msg + " - see the log above."; btnLaunch.Visibility = Visibility.Collapsed; SetFace("sad");
            }
            var dt = new DispatcherTimer(); dt.Interval = TimeSpan.FromMilliseconds(500);
            dt.Tick += delegate { dt.Stop(); StartAction("Status", false); };
            dt.Start();
        }

        // ---- actions ----
        static void StartAction(string action, bool keep)
        {
            if (busy) return;
            busy = true; cur = action;
            if (action != "Status")
            {
                progressPanel.Visibility = Visibility.Visible; banner.Visibility = Visibility.Collapsed; confirm.Visibility = Visibility.Collapsed;
                logText.Text = ""; fill.BeginAnimation(FrameworkElement.WidthProperty, null); fill.Width = 0;
                statusText.Text = "Starting..."; SetButtons(false); SetFace("attentive"); StartBob();
            }
            else if (firstStatus) SetFace("curious");

            var th = new Thread(delegate ()
            {
                try
                {
                    if (action == "Status") DoStatus();
                    else if (action == "Uninstall") DoUninstall(keep);
                    else DoInstall(action == "Repair");
                }
                catch (Exception ex) { UI(delegate { FinishResult(false, "Setup error: " + ex.Message); }); }
            });
            th.IsBackground = true; th.Start();
        }

        static void DoStatus()
        {
            string node = NodeVer();
            bool py = HasCmd("py") || HasCmd("python") || HasCmd("python3");
            bool ol = HasCmd("ollama");
            bool built = File.Exists(Exe);
            bool installed = File.Exists(DeskLnk) || built;
            UI(delegate { ApplyState(node != null, py, ol, built, installed); FinishStatus(); });
        }

        static void DoInstall(bool repair)
        {
            string node = NodeVer();
            if (node == null)
            {
                Log("ERROR: Node.js is required to build Glacial.");
                Log("Install the LTS from https://nodejs.org/en/download, then run this again.");
                UI(delegate { FinishResult(false, "Node.js missing"); }); return;
            }
            Log("Node.js " + node + " detected.");
            if (repair) { Status("Stopping Glacial..."); KillGlacial(); }
            if (!File.Exists(Path.Combine(Root, "package.json")))
            {
                Log("ERROR: can't find Glacial's source at " + Root);
                UI(delegate { FinishResult(false, "source not found"); }); return;
            }

            Status("Installing dependencies - npm install..."); Prog(8);
            if (RunProc("cmd.exe", "/c npm install", Root) != 0) { UI(delegate { FinishResult(false, "npm install failed"); }); return; }
            Prog(55);
            Status("Building Glacial - npm run build...");
            if (RunProc("cmd.exe", "/c npm run build", Root) != 0) { UI(delegate { FinishResult(false, "build failed"); }); return; }
            Prog(85);
            if (!File.Exists(Exe)) { UI(delegate { FinishResult(false, "Glacial.exe was not produced by the build"); }); return; }

            Status("Creating shortcuts..."); Prog(92);
            bool d1 = false, d2 = false;
            UI(delegate { d1 = MakeShortcut(DeskLnk, Exe); d2 = MakeShortcut(MenuLnk, Exe); });
            if (d1) Log("Desktop shortcut created.");
            if (d2) Log("Start-menu shortcut created.");
            if (HasCmd("py") || HasCmd("python") || HasCmd("python3")) Log("Python found - the local voice helpers (Whisper + Kokoro) finish setting up on first launch.");
            else Log("No Python 3.10-3.13 found - install it (python.org) for local voice; Glacial still runs without it.");
            if (!HasCmd("ollama")) Log("Tip: install Ollama (ollama.com) and run \"ollama pull qwen2.5vl:7b\" for a fully-local brain, or add a cloud API key in Settings > Model.");
            Prog(100);
            UI(delegate { FinishResult(true, repair ? "Repaired" : "Installed"); });
        }

        static void DoUninstall(bool keep)
        {
            Status("Stopping Glacial..."); Prog(10); KillGlacial();
            Status("Removing shortcuts..."); Prog(30); TryDeleteFile(DeskLnk); TryDeleteFile(MenuLnk);
            Status("Removing startup entry..."); Prog(45); RemoveRunEntries();
            Status("Removing the built app..."); Prog(65); TryDeleteDir(Path.Combine(Root, "dist"));
            if (keep) Log("Kept your settings, API keys and conversations (%APPDATA%\\glacial).");
            else { Status("Removing settings & data..."); Prog(85); TryDeleteDir(UserData); Log("Removed settings, API keys, conversations and the voice runtime."); }
            Prog(100);
            Log("Left in place: your source folder and node_modules (delete those manually to reclaim disk).");
            UI(delegate { FinishResult(true, "Uninstalled"); });
        }

        // ---- helpers ----
        static string NodeVer()
        {
            string o = RunCapture("cmd.exe", "/c node -v");
            return (!string.IsNullOrEmpty(o) && o.StartsWith("v")) ? o : null;
        }
        static bool HasCmd(string name) { return !string.IsNullOrEmpty(RunCapture("cmd.exe", "/c where " + name)); }

        static string RunCapture(string file, string args)
        {
            try
            {
                var psi = new ProcessStartInfo(file, args) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true, RedirectStandardError = true };
                var p = Process.Start(psi);
                string o = p.StandardOutput.ReadToEnd(); p.StandardError.ReadToEnd(); p.WaitForExit();
                return p.ExitCode == 0 ? o.Trim() : null;
            }
            catch { return null; }
        }

        static int RunProc(string file, string args, string wd)
        {
            try
            {
                var psi = new ProcessStartInfo(file, args)
                {
                    WorkingDirectory = wd, UseShellExecute = false, CreateNoWindow = true,
                    RedirectStandardOutput = true, RedirectStandardError = true,
                    StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8
                };
                var p = new Process(); p.StartInfo = psi;
                p.OutputDataReceived += delegate (object s, DataReceivedEventArgs e) { if (e.Data != null) Log(e.Data); };
                p.ErrorDataReceived += delegate (object s, DataReceivedEventArgs e) { if (e.Data != null) Log(e.Data); };
                p.Start(); p.BeginOutputReadLine(); p.BeginErrorReadLine(); p.WaitForExit();
                return p.ExitCode;
            }
            catch (Exception ex) { Log("ERROR launching " + file + ": " + ex.Message); return -1; }
        }

        static void KillGlacial()
        {
            try { foreach (var p in Process.GetProcessesByName("Glacial")) { try { p.Kill(); p.WaitForExit(2000); } catch { } } } catch { }
        }

        static bool MakeShortcut(string path, string target)
        {
            try
            {
                Type t = Type.GetTypeFromProgID("WScript.Shell");
                object sh = Activator.CreateInstance(t);
                object lnk = t.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, sh, new object[] { path });
                Type lt = lnk.GetType();
                lt.InvokeMember("TargetPath", BindingFlags.SetProperty, null, lnk, new object[] { target });
                lt.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, lnk, new object[] { Path.GetDirectoryName(target) });
                lt.InvokeMember("IconLocation", BindingFlags.SetProperty, null, lnk, new object[] { target + ",0" });
                lt.InvokeMember("Description", BindingFlags.SetProperty, null, lnk, new object[] { "Glacial - your AI desktop companion" });
                lt.InvokeMember("Save", BindingFlags.InvokeMethod, null, lnk, null);
                return true;
            }
            catch { return false; }
        }

        static void RemoveRunEntries()
        {
            try
            {
                using (RegistryKey k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true))
                {
                    if (k == null) return;
                    foreach (var name in k.GetValueNames())
                    {
                        string v = Convert.ToString(k.GetValue(name));
                        if (!string.IsNullOrEmpty(v) && v.IndexOf("Glacial", StringComparison.OrdinalIgnoreCase) >= 0) k.DeleteValue(name, false);
                    }
                }
            }
            catch { }
        }

        static void TryDeleteFile(string p) { try { if (File.Exists(p)) File.Delete(p); } catch { } }
        static void TryDeleteDir(string p) { try { if (Directory.Exists(p)) Directory.Delete(p, true); } catch (Exception ex) { Log("Could not fully remove " + p + ": " + ex.Message); } }
    }
}
