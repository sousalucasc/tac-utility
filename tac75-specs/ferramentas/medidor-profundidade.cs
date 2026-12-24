using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Globalization; using System.IO; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms; using Microsoft.Win32.SafeHandles;

// Mede a profundidade da tecla D ao vivo. Nao grava nenhuma configuracao: o unico
// comando enviado e o 0x1B, que liga (1) e desliga (0) o envio da profundidade.
static class Hid {
  [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
  [DllImport("hid.dll", SetLastError=true)] static extern bool HidD_SetFeature(SafeFileHandle h, byte[] b, int n);
  [DllImport("setupapi.dll")] static extern IntPtr SetupDiGetClassDevs(ref Guid g, IntPtr e, IntPtr p, int f);
  [StructLayout(LayoutKind.Sequential)] struct IFD { public int cb; public Guid g; public int f; public IntPtr r; }
  [DllImport("setupapi.dll")] static extern bool SetupDiEnumDeviceInterfaces(IntPtr s, IntPtr d, ref Guid g, int i, ref IFD o);
  [DllImport("setupapi.dll", CharSet=CharSet.Unicode)] static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr s, ref IFD i, IntPtr d, int n, out int req, IntPtr x);
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern SafeFileHandle CreateFile(string p, uint a, uint sh, IntPtr s, uint c, uint f, IntPtr t);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool ReadFile(SafeFileHandle h, byte[] b, int n, out int got, IntPtr o);
  public static SafeFileHandle Open(string part, uint access) {
    Guid g; HidD_GetHidGuid(out g); IntPtr s = SetupDiGetClassDevs(ref g, IntPtr.Zero, IntPtr.Zero, 0x12);
    IFD d = new IFD(); d.cb = Marshal.SizeOf(typeof(IFD));
    for (int i = 0; SetupDiEnumDeviceInterfaces(s, IntPtr.Zero, ref g, i, ref d); i++) {
      int r; SetupDiGetDeviceInterfaceDetail(s, ref d, IntPtr.Zero, 0, out r, IntPtr.Zero);
      IntPtr b = Marshal.AllocHGlobal(r); Marshal.WriteInt32(b, IntPtr.Size == 8 ? 8 : 6);
      SetupDiGetDeviceInterfaceDetail(s, ref d, b, r, out r, IntPtr.Zero);
      string p = Marshal.PtrToStringUni(new IntPtr(b.ToInt64() + 4)); Marshal.FreeHGlobal(b);
      if (p.ToLower().Contains(part)) { SafeFileHandle h = CreateFile(p, access, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h.IsInvalid) throw new Exception("abrir " + part + ": erro " + Marshal.GetLastWin32Error()); return h; }
    }
    throw new Exception("interface nao encontrada: " + part);
  }
  public static bool Report(SafeFileHandle h, bool on) {
    byte[] o = new byte[65]; o[1] = 0x1B; o[2] = (byte)(on ? 1 : 0); o[8] = (byte)(255 - ((o[1] + o[2]) & 255));
    return HidD_SetFeature(h, o, 65);
  }
}

class Meter : Form {
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int k);
  const double U = 200.0; const int NEED = 4; double first = -1; bool weak;
  readonly Stopwatch sw = Stopwatch.StartNew(); readonly object gate = new object();
  readonly List<string> log = new List<string>(); readonly Dictionary<string,int> tails = new Dictionary<string,int>();
  volatile int depth; volatile bool down; volatile bool stop; long reports;
  int peak; int fullMax; int phase = 1; int count; readonly string outDir; readonly bool selfTest; string error;
  SafeFileHandle cfg, inp;
  readonly System.Windows.Forms.Timer ui = new System.Windows.Forms.Timer();

  Meter(string dir, bool test) {
    outDir = dir; selfTest = test;
    Text = "Teste da deadzone - teclas D e B"; ClientSize = new Size(620, 400); TopMost = true; DoubleBuffered = true;
    StartPosition = FormStartPosition.CenterScreen; BackColor = Color.FromArgb(24, 25, 30); ForeColor = Color.White; KeyPreview = true;
    KeyDown += delegate(object s, KeyEventArgs e) { e.SuppressKeyPress = true; };
    Shown += delegate { Begin(); Activate(); };
    FormClosing += delegate { End(); };
    ui.Interval = 16; ui.Tick += delegate { Invalidate(); if (phase == 3 || sw.Elapsed.TotalSeconds > (selfTest ? 2 : first < 0 ? 60 : first + 60)) Close(); };
  }

  void Begin() {
    try {
      cfg = Hid.Open("vid_3151&pid_502d&mi_02", 0xC0000000); inp = Hid.Open("vid_3151&pid_502d&mi_01&col05", 0x80000000);
      if (!Hid.Report(cfg, true)) throw new Exception("o teclado recusou ligar o envio");
      Thread a = new Thread(ReadLoop); a.IsBackground = true; a.Priority = ThreadPriority.Highest; a.Start();
      Thread b = new Thread(KeyLoop); b.IsBackground = true; b.Priority = ThreadPriority.AboveNormal; b.Start();
    } catch (Exception e) { error = e.Message; }
    ui.Start();
  }

  void End() {
    if (stop) return; stop = true; ui.Stop();
    bool off = false; try { off = cfg != null && Hid.Report(cfg, false); } catch { }
    lock (gate) {
      File.WriteAllLines(Path.Combine(outDir, "log.csv"), log.ToArray());
      StringBuilder s = new StringBuilder();
      s.AppendLine("erro=" + error + " relatorios=" + reports + " envio_desligado=" + off + " fase=" + phase + " contagem=" + count + " max=" + (fullMax / U).ToString("0.000", CultureInfo.InvariantCulture));
      foreach (KeyValuePair<string,int> t in tails) s.AppendLine("bytes " + t.Key + " x" + t.Value);
      File.WriteAllText(Path.Combine(outDir, "summary.txt"), s.ToString());
    }
  }

  void Add(string kind) { log.Add(string.Format(CultureInfo.InvariantCulture, "{0:0.000},{1},{2},{3}", sw.Elapsed.TotalMilliseconds, kind, depth, phase)); }

  void ReadLoop() {
    byte[] b = new byte[32]; int got;
    while (!stop) {
      if (!Hid.ReadFile(inp, b, 32, out got, IntPtr.Zero)) { error = "leitura: erro " + Marshal.GetLastWin32Error(); return; }
      if (got < 5 || b[1] != 27 || b[4] != (phase == 1 ? 21 : 40)) continue;
      lock (gate) {
        if (first < 0) first = sw.Elapsed.TotalSeconds; reports++; depth = b[2] | b[3] << 8;
        string t = b[4] + " " + b[5] + " " + b[6] + " " + b[7]; int n; tails.TryGetValue(t, out n); if (n > 0 || tails.Count < 40) tails[t] = n + 1;
        Add("z");
        if (depth > peak) peak = depth; if (depth > fullMax) fullMax = depth;
        if (depth <= 20 && peak >= 160) {
          bool bottom = peak >= 690; weak = !bottom;
          if (bottom) { count++; if (count >= NEED) { count = 0; phase++; } }
          peak = 0;
        } else if (depth <= 20) peak = 0;
      }
    }
  }

  void KeyLoop() {
    while (!stop) {
      bool d = (GetAsyncKeyState(phase == 1 ? 0x44 : 0x42) & 0x8000) != 0;
      if (d != down) { lock (gate) { down = d; Add(d ? "down" : "up"); } }
      Thread.SpinWait(2000);
      if (depth == 0 && !d) Thread.Sleep(1);
    }
  }

  protected override void OnPaint(PaintEventArgs e) {
    Graphics g = e.Graphics; g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.ClearTypeGridFit;
    using (Font big = new Font("Segoe UI Semibold", 17)) using (Font mid = new Font("Segoe UI", 12)) using (Font num = new Font("Segoe UI Semibold", 34)) using (Brush dim = new SolidBrush(Color.FromArgb(170, 175, 190))) {
      if (error != null) { g.DrawString("Erro: " + error, mid, Brushes.OrangeRed, new RectangleF(24, 24, 570, 200)); return; }
      string h = phase == 1 ? "1 de 2: aperte a D com FORCA" : "2 de 2: agora a tecla B, com FORCA";
      string s = weak ? "Esse nao chegou ao fundo. Aperte mais forte." : "Va ate o fundo, segure um instante e solte devagar.";
      g.DrawString(h, big, Brushes.White, 24, 22); g.DrawString(s, mid, dim, 26, 62);
      g.DrawString(Math.Min(count, NEED) + " de " + NEED, big, Brushes.MediumSpringGreen, 24, 100);
      g.DrawString((depth / U).ToString("0.00") + " mm", num, Brushes.White, 20, 165);
      g.DrawString(down ? "LIGADA" : "desligada", big, down ? Brushes.MediumSpringGreen : dim, 24, 245);
      if (!ContainsFocus) g.DrawString("Clique nesta janela antes de comecar.", mid, Brushes.Orange, 26, 330);
      else if (reports == 0) g.DrawString("Aguardando voce apertar...", mid, dim, 26, 330);
      int H = 340; double top = Math.Max(fullMax, 700); int y = (int)(H * Math.Min(1.0, depth / top));
      using (Brush bg = new SolidBrush(Color.FromArgb(45, 47, 56))) g.FillRectangle(bg, 510, 30, 70, H);
      g.FillRectangle(down ? Brushes.MediumSpringGreen : Brushes.MediumPurple, 510, 30, 70, y);
    }
  }

  [STAThread] static void Main(string[] a) { Application.EnableVisualStyles(); Application.Run(new Meter(a[0], a.Length > 1)); }
}


