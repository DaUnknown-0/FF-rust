// The switch between C# and Rust, played through with small made-up DLLs in a temporary folder.
using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using Mono.Cecil;
using TorRust;

int bad = 0;
foreach (var (name, test) in new (string, Action<Game>)[]
{
    ("on, off: everything is as before", g =>
    {
        string before = g.Look();
        g.Want("rust"); g.Start();
        g.Is(g.Name("Alpha.dll") == "Alpha rust" && g.Name("sub/My Beta.dll") == null && g.Name("Beta.dll") == "Beta rust", "Rust is in place");
        g.Is(g.Has("native/alpha.dll") && g.Has("TorRustHost.dll") && !g.Has("Gamma.dll") && !g.Has("native/gamma.dll"), "only what the player has");
        g.Is(g.Name("Other.dll") == "Other", "a mod without a Rust version stays C#");
        g.Menu(); g.Start(); g.Is(g.State["active"] == "rust", "stays on"); g.Menu();
        g.Want(""); g.Start();
        g.Is(g.Look() == before, "the same files as before\n" + before + "\n" + g.Look());
        g.Is(!Directory.Exists(Path.Combine(g.Plugins, "native")), "no empty folder left");
    }),
    ("crash during the start: the original comes back", g =>
    {
        string before = g.Look();
        g.Want("rust"); g.Start(); g.Start();
        g.Is(g.Look() == before && g.State["failed"] == "start" && !g.State.Wanted, "back, with the reason");
        g.Start(); g.Is(g.Look() == before, "and stays");
        g.Want("rust"); g.Start(); g.Is(g.State["active"] == "rust" && g.State["failed"] == "", "can be tried again");
    }),
    ("a native DLL did not start: the reason is kept", g =>
    {
        g.Want("rust"); g.Start(); g.Set("failed", "Alpha: file not found"); g.Start();
        g.Is(g.State["failed"] == "Alpha: file not found" && g.Name("Alpha.dll") == "Alpha", "back, with the reason");
    }),
    ("no package", g => { string b = g.Look(); Directory.Delete(g.Package, true); g.Want("rust"); g.Start(); g.Is(g.Look() == b && g.State["failed"] == "missing", "nothing changed"); }),
    ("damaged file", g => { string b = g.Look(); File.AppendAllText(Path.Combine(g.Package, "native/alpha.dll"), "x"); g.Want("rust"); g.Start(); g.Is(g.Look() == b && g.State["failed"] == "damaged native/alpha.dll", "nothing changed"); }),
    ("damaged file of the same length", g => { string b = g.Look(), f = Path.Combine(g.Package, "native/alpha.dll"); var d = File.ReadAllBytes(f); d[3] ^= 1; File.WriteAllBytes(f, d); g.Want("rust"); g.Start(); g.Is(g.Look() == b && g.State["failed"].StartsWith("damaged"), "nothing changed"); }),
    ("built for the other bits", g => { string b = g.Look(), m = Path.Combine(g.Package, "manifest.txt"); File.WriteAllText(m, File.ReadAllText(m).Replace("bits|64", "bits|32")); g.Want("rust"); g.Start(); g.Is(g.Look() == b && g.State["failed"] == "bits", "nothing changed"); }),
    ("a path that leads out of the folder", g => { File.AppendAllText(Path.Combine(g.Package, "manifest.txt"), "\nfile|00|1|../../evil.dll"); g.Want("rust"); g.Start(); g.Is(g.State["failed"] == "missing", "refused"); }),
    ("broken off in the middle", g =>
    {
        string b = g.Look();
        g.Want("rust"); g.Start(); g.Set("active", "switching"); g.Set("want", "");
        File.Delete(Path.Combine(g.Plugins, "Beta.dll"));
        g.Start(); g.Is(g.Look() == b, "taken back");
    }),
    ("a file is in use while it changes over", g =>
    {
        string b = g.Look();
        g.Want("rust");
        using (File.Open(Path.Combine(g.Plugins, "sub/My Beta.dll"), FileMode.Open, FileAccess.Read, FileShare.Read)) g.Start();
        g.Is(g.Look() == b && g.State["failed"].StartsWith("files"), "taken back, " + g.State["failed"]);
    }),
    ("newer package", g => { g.Want("rust"); g.Start(); g.Menu(); g.Pack("1.0.0.202"); g.Start(); g.Is(g.State["version"] == "1.0.0.202" && g.Name("Alpha.dll") == "Alpha rust", "changed over"); g.Menu(); g.Want(""); g.Start(); g.Is(g.Name("Alpha.dll") == "Alpha", "and back"); }),
    ("a C# mod comes along while Rust is on", g => { g.Want("rust"); g.Start(); g.Menu(); g.Dll(Path.Combine(g.Plugins, "Gamma.dll"), "Gamma"); g.Start(); g.Is(g.Name("Gamma.dll") == "Gamma rust" && g.State["mods"] == "a,b,c", "runs in Rust too"); g.Menu(); g.Want(""); g.Start(); g.Is(g.Name("Gamma.dll") == "Gamma", "and back"); }),
    ("the player puts another C# DLL over a loader", g =>
    {
        g.Want("rust"); g.Start(); g.Menu(); g.Dll(Path.Combine(g.Plugins, "Alpha.dll"), "Alpha", "newer"); g.Want(""); g.Start();
        g.Is(g.Name("Alpha.dll") == "Alpha newer" && File.Exists(Path.Combine(g.Root, "rust/replaced/Alpha.dll")), "his DLL stays, the old one is kept");
    }),
    ("never switched on", g => { string b = g.Look(); g.Start(); g.Is(g.Look() == b && !File.Exists(Path.Combine(g.Root, "rust/state.txt")), "nothing written"); }),
})
{
    var g = new Game();
    try { test(g); } catch (Exception e) { g.Errors++; Console.WriteLine(e); }
    Console.WriteLine($"{(g.Errors == 0 ? "ok  " : "FAIL")} {name}");
    bad += g.Errors;
    Directory.Delete(g.Root, true);
}
return bad;

internal sealed class Game
{
    public readonly string Root = Path.Combine(Path.GetTempPath(), "rustswitch-" + Guid.NewGuid().ToString("N"));
    public string Plugins => Path.Combine(Root, "plugins");
    public string Package => Path.Combine(Root, "rust", "package");
    public int Errors;
    public RustState State => new(Root);

    public Game()
    {
        Directory.CreateDirectory(Path.Combine(Plugins, "sub"));
        Dll(Path.Combine(Plugins, "Alpha.dll"), "Alpha"); Dll(Path.Combine(Plugins, "sub/My Beta.dll"), "Beta"); Dll(Path.Combine(Plugins, "Other.dll"), "Other");
        Pack("1.0.0.201");
    }
    public void Pack(string version)
    {
        Directory.CreateDirectory(Path.Combine(Package, "native"));
        foreach (string n in new[] { "Alpha", "Beta", "Gamma" }) { Dll(Path.Combine(Package, n + ".dll"), n, version + " rust"); File.WriteAllText(Path.Combine(Package, "native", n.ToLower() + ".dll"), "native " + n + version); }
        Dll(Path.Combine(Package, "TorRustHost.dll"), "TorRustHost");
        File.WriteAllBytes(Path.Combine(Package, "switch.bin"), new byte[] { 1 });
        var files = Directory.GetFiles(Package, "*.dll", SearchOption.AllDirectories).Select(f => $"file|{Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(f)))}|{new FileInfo(f).Length}|{Path.GetRelativePath(Package, f).Replace('\\', '/')}");
        File.WriteAllLines(Path.Combine(Package, "manifest.txt"), new[] { "version|" + version, "bits|64", $"patcher|{Convert.ToHexString(SHA256.HashData(new byte[] { 1 }))}|1|switch.bin", "mod|a|Alpha|1|1|Alpha|Alpha.dll,native/alpha.dll", "mod|b|Beta|1|1|Beta|Beta.dll,native/beta.dll", "mod|c|Gamma|1|1|Gamma|Gamma.dll,native/gamma.dll" }.Concat(files));
    }
    public void Dll(string path, string name, string note = "")
    {
        using var a = AssemblyDefinition.CreateAssembly(new AssemblyNameDefinition(name, new Version(1, 0)), name, ModuleKind.Dll);
        if (note.EndsWith("rust")) a.MainModule.AssemblyReferences.Add(new AssemblyNameReference("TorRustHost", new Version(1, 0)));
        a.MainModule.Types.Add(new TypeDefinition("", note == "" ? "Plain" : note, TypeAttributes.Class, a.MainModule.TypeSystem.Object));
        a.Write(path);
    }
    /// <summary>Assembly name and what makes it special, null when the file is not there.</summary>
    public string Name(string file)
    {
        string path = Path.Combine(Plugins, file);
        if (!File.Exists(path)) return null;
        using var a = AssemblyDefinition.ReadAssembly(new MemoryStream(File.ReadAllBytes(path)));
        string note = a.MainModule.Types.Last().Name;
        return a.Name.Name + (note == "Plain" ? "" : " " + note.Split(' ').Last());
    }
    public bool Has(string file) => File.Exists(Path.Combine(Plugins, file));
    public string Look() => string.Join("\n", Directory.GetFiles(Plugins, "*", SearchOption.AllDirectories).OrderBy(f => f).Select(f => Path.GetRelativePath(Plugins, f) + " " + Convert.ToHexString(MD5.HashData(File.ReadAllBytes(f)))));
    public void Set(string key, string value) { var s = State; s[key] = value; s.Save(); }
    public void Want(string what) => Set("want", what);
    public void Menu() => Set("start", "ok");
    public void Start() => Swap.AtStart(Root, Plugins, _ => { });
    public void Is(bool ok, string what) { if (!ok) { Errors++; Console.WriteLine("     not true: " + what); } }
}
