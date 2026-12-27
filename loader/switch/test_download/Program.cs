// Where the button gets the Rust version from: the C# side of Forgotten Fixes as it is, against a small web server of its own.
using System.IO.Compression;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using TorRust;
using UsefulTORStuff;

namespace BepInEx { static class Paths { public static string BepInExRootPath = "", PatcherPluginPath = ""; } }
namespace UsefulTORStuff
{
    class Log { public void LogWarning(object o) { } public void LogInfo(object o) { } public void LogError(object o) { } }
    static class UsefulTORStuffPlugin { public static Log Logger = new(); public const string PluginVersion = "1.10.0"; }
    static class VersionDisplay { public static bool On = true; public static bool ShowTestVersions() => On; }
    static class UTSLocalization { public static string Tr(string key) => key; }
    class Mod { public string Guid = "", Name = ""; }
    static class ModManagerRegistry { public static List<Mod> GetAllMods() => new(); }
}

static class Program
{
    static readonly Dictionary<string, byte[]> Web = new();
    static bool answers = true;
    static int asked;
    static string root = "";
    static int bad;

    static byte[] Zip(string version, bool broken = false, int bits = 0)
    {
        byte[] file = Encoding.UTF8.GetBytes("dll of " + version), patcher = Encoding.UTF8.GetBytes("patcher");
        string Hash(byte[] b) => Convert.ToHexString(SHA256.HashData(b));
        string manifest = $"version|{version}\nbits|{(bits == 0 ? IntPtr.Size * 8 : bits)}\nsomething|from the future\nmod|g|N|1.10.0.1|1.0.0|A|A.dll\nfile|{Hash(file)}|{file.Length}|A.dll\npatcher|{Hash(patcher)}|{patcher.Length}|TorRustSwitch.dll\n";
        using var m = new MemoryStream();
        using (var z = new ZipArchive(m, ZipArchiveMode.Create, true))
            foreach (var (name, data) in new[] { ("manifest.txt", Encoding.UTF8.GetBytes(manifest)), ("A.dll", broken ? file[1..] : file), ("TorRustSwitch.dll", patcher) })
                using (var s = z.CreateEntry(name).Open()) s.Write(data);
        return m.ToArray();
    }
    static void Release(params (string tag, byte[] zip, bool wrongHash)[] releases)
    {
        Web.Clear();
        Link("{\"repo\": \"DaUnknown-0/FF-rust\", \"channel\": \"test\"}");
        const string repo = "/DaUnknown-0/FF-rust/releases";
        var feed = new StringBuilder("<?xml version=\"1.0\"?><feed>");
        foreach (var (tag, zip, wrongHash) in releases)
        {
            feed.Append($"<entry><link rel=\"alternate\" href=\"https://github.com{repo}/tag/{tag}\"/><title>{tag}</title></entry>");
            Web[$"{repo}/download/{tag}/tor-mods-rust.zip"] = zip;
            Web[$"{repo}/download/{tag}/tor-mods-rust.zip.sha256"] = Encoding.UTF8.GetBytes(Convert.ToHexString(SHA256.HashData(wrongHash ? new byte[1] : zip)));
        }
        Web[repo + ".atom"] = Encoding.UTF8.GetBytes(feed + "</feed>");
        Web["/repos/DaUnknown-0/FF-rust/releases"] = Encoding.UTF8.GetBytes("[]");
    }
    const string LinkPath = "/DaUnknown-0/Useful-TOR-stuff/raw/main/rust.json";
    static void Link(string text) => Web[LinkPath] = Encoding.UTF8.GetBytes(text);
    static void Fresh() { if (root != "" && Directory.Exists(root)) Directory.Delete(root, true); root = Path.Combine(Path.GetTempPath(), "rustdl" + Guid.NewGuid().ToString("N")); Directory.CreateDirectory(root); BepInEx.Paths.BepInExRootPath = root; }
    static async Task Check(string what, string want)
    {
        var (package, problem, detail) = await RustSwitch.Prepare();
        string got = package != null ? package.Version + (package.Damaged() == null ? "" : " damaged") : problem.Split('_')[^1];
        bool changed = File.Exists(Path.Combine(root, "rust", "state.txt")) || Directory.Exists(Path.Combine(root, "rust", "package.new"));
        bool ok = got == want && !changed;
        if (!ok) bad++;
        Console.WriteLine($"{(ok ? "ok    " : "FAILED")} {what}: {got}{(detail == "" ? "" : $" ({detail})")}{(ok ? "" : $", expected {want}")}");
    }
    static async Task Main()
    {
        int port = 22790;
        var server = new HttpListener();
        server.Prefixes.Add($"http://127.0.0.1:{port}/");
        server.Start();
        _ = Task.Run(async () =>
        {
            while (true)
            {
                var c = await server.GetContextAsync();
                asked++;
                if (!answers) { c.Response.Abort(); continue; }
                if (Web.TryGetValue(c.Request.Url!.AbsolutePath, out var b)) c.Response.OutputStream.Write(b); else c.Response.StatusCode = 404;
                c.Response.Close();
            }
        });
        ReleaseFeed.Web = ReleaseFeed.Api = $"http://127.0.0.1:{port}";

        // This program runs with 64 bits (dotnet run) or 32 (dotnet run -a x86), like the two editions of the game.
        foreach (bool test in new[] { true, false })
        {
            VersionDisplay.On = test;
            string got = RustSwitch.Blocked ?? "usable", want = IntPtr.Size == 8 ? "uts.modmanagerui.rust_bits" : test ? "usable" : "uts.modmanagerui.rust_needs_test";
            if (got != want) bad++;
            Console.WriteLine($"{(got == want ? "ok    " : "FAILED")} {IntPtr.Size * 8} bits, test versions {(test ? "on" : "off")}: {got}");
        }
        Fresh(); Release(("v1.10.0.1", Zip("1.10.0.1", bits: IntPtr.Size == 8 ? 32 : 64), false));
        await Check("a package for the other number of bits", "bits");
        Fresh(); Web.Clear();
        await Check("no link in the old repository", "none");
        Link("{\"repo\": \"DaUnknown-0/FF-rust\", \"channel\": \"test\"}");
        asked = 0;
        await Check("the link leads to a private repository (404)", "none");
        if (asked != 2) { bad++; Console.WriteLine($"FAILED {asked} requests instead of 2"); }
        if (Directory.EnumerateFileSystemEntries(root).Any()) { bad++; Console.WriteLine("FAILED something was written although there is no release"); }
        Release();
        await Check("a repository without releases", "none");
        answers = false;
        await Check("no network", "offline");
        answers = true;
        Release(("v1.10.0.1", Zip("1.10.0.1"), false));
        await Check("the first release", "1.10.0.1");
        answers = false;
        await Check("no network, but the package is here", "1.10.0.1");
        answers = true;
        Release(("v1.10.0.2", Zip("1.10.0.2"), false), ("v1.10.0.1", Zip("1.10.0.1"), false));
        await Check("a newer release", "1.10.0.2");
        Release(("v1.10.0.1", Zip("1.10.0.1"), false));
        await Check("the package here is newer", "1.10.0.2");
        Release(("v1.10.0.3", Zip("1.10.0.3"), true));
        await Check("newer release with a wrong checksum: keeps the one that is here", "1.10.0.2");
        Release(("v1.10.0.3", Zip("1.10.0.3", true), false));
        await Check("newer release damaged inside: keeps the one that is here", "1.10.0.2");
        File.WriteAllText(Path.Combine(root, "rust/package/A.dll"), "x");
        Release(("v1.10.0.2", Zip("1.10.0.2"), false));
        await Check("damaged package here, the release repairs it", "1.10.0.2");
        File.WriteAllText(Path.Combine(root, "rust/package/A.dll"), "x");
        Web.Clear();
        await Check("damaged package here, no release", "damaged");
        Fresh(); Release(("v1.10.0.1", Zip("1.10.0.1"), true));
        await Check("nothing here, wrong checksum", "damaged");
        Fresh(); Release(("v1.10.0.1", Encoding.UTF8.GetBytes("<html>"), false));
        await Check("nothing here, the file is no archive", "damaged");
        Fresh(); Release(("v1.10.0.1", Zip("1.10.0.1"), false)); Web.Remove("/DaUnknown-0/FF-rust/releases/download/v1.10.0.1/tor-mods-rust.zip.sha256");
        await Check("release without a checksum", "none");
        foreach (var (what, link) in new[] {
            ("another owner", "{\"repo\": \"Somebody/FF-rust\", \"channel\": \"test\"}"), ("a path in the name", "{\"repo\": \"DaUnknown-0/../Somebody/x\", \"channel\": \"test\"}"),
            ("a line break behind the name", "{\"repo\": \"DaUnknown-0/FF-rust\\n\", \"channel\": \"test\"}"), ("a whole address", "{\"repo\": \"https://example.com/DaUnknown-0/FF-rust\", \"channel\": \"test\"}"),
            ("an unknown channel", "{\"repo\": \"DaUnknown-0/FF-rust\", \"channel\": \"x\"}"), ("no channel", "{\"repo\": \"DaUnknown-0/FF-rust\"}"),
            ("no json", "<html>"), ("empty", ""), ("a list", "[1]"), ("a number", "{\"repo\": 5, \"channel\": \"test\"}") })
        { Fresh(); Release(("v1.10.0.1", Zip("1.10.0.1"), false)); Link(link); await Check("link: " + what, "none"); }
        Fresh(); Release(("v1.10.0.3", Zip("1.10.0.3"), false), ("v2.0.0", Zip("2.0.0"), false)); Link("{\"repo\": \"DaUnknown-0/FF-rust\", \"channel\": \"full\", \"later\": {}}");
        await Check("link: full releases only", "2.0.0");
        Fresh(); Release(("v1.10.0.1", Zip("1.10.0.1"), false)); Web["/DaUnknown-0/Rust-2/x"] = new byte[0];
        foreach (var k in Web.Keys.Where(k => k.Contains("/FF-rust/")).ToList()) { Web[k.Replace("/FF-rust/", "/Rust-2/")] = Web[k]; Web.Remove(k); }
        Link("{\"repo\": \"DaUnknown-0/Rust-2\", \"channel\": \"test\"}");
        await Check("link: moved to another repository", "1.10.0.1");
        Directory.Delete(root, true);
        Console.WriteLine(bad == 0 ? "all fine" : $"{bad} FAILED");
        Environment.Exit(bad);
    }
}
