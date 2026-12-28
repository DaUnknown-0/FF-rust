// Puts the Rust version into BepInEx/plugins or takes it out again. Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
// Runs before the plugins are looked for, so no file is in use. The C# DLLs are moved aside, never changed and never deleted.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;

namespace TorRust
{
    internal sealed class Swap
    {
        private readonly string bepInEx, plugins, original;
        private readonly Action<string> log;
        private readonly RustState state;
        private string Installed => Path.Combine(bepInEx, "rust", "installed.txt");

        private Swap(string bepInEx, string plugins, Action<string> log)
        {
            (this.bepInEx, this.plugins, this.log) = (bepInEx, plugins, log);
            original = Path.Combine(bepInEx, "rust", "original");
            state = new RustState(bepInEx);
        }

        /// <summary>Once per start of the game, before the plugins are loaded.</summary>
        public static void AtStart(string bepInEx, string plugins, Action<string> log) => new Swap(bepInEx, plugins, log).Run();

        private void Run()
        {
            if (!state.Wanted && !state.Active && state["active"] != "switching") return;
            if (state["active"] == "switching") { log("the last change was broken off, taking it back"); Restore(); }
            else if (state.Active && state["start"] != "ok") GiveUp(state["failed"] != "" ? state["failed"] : "start");
            var package = state.Wanted ? RustPackage.Read(bepInEx) : null;
            if (state.Active && (!state.Wanted || package == null || !Intact(package))) Restore();
            if (!state.Wanted) { state.Save(); return; }
            if (!state.Active)
            {
                string wrong = package == null ? "missing" : !package.Fits ? "bits" : package.Damaged() is string f ? "damaged " + f : null;
                if (wrong != null) { GiveUp(wrong); state.Save(); return; }
                try { Install(package); }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException) { log(e.ToString()); GiveUp("files " + e.Message); state.Save(); return; }
            }
            state["start"] = "begun";
            state["failed"] = "";
            state.Save();
            log($"Rust test version {package.Version} is active");
        }

        private void GiveUp(string why)
        {
            log($"the original mods stay active: {why}");
            if (state["active"] != "") Restore();
            (state["want"], state["failed"], state["start"]) = ("", why, "");
        }

        /// <summary>The files in plugins are the ones of this package, and no C# mod has come along that it has as well.</summary>
        private bool Intact(RustPackage package)
        {
            var ours = Lines(Installed);
            return state["version"] == package.Version
                && ours.All(f => package.Files.Any(i => i.Path == f && File.Exists(At(f)) && new FileInfo(At(f)).Length == i.Size))
                && !Plugins().Any(p => p.Name != null && !ours.Contains(Path.GetRelativePath(plugins, p.File).Replace('\\', '/')) && (package.Mods.Any(m => m.Assembly == p.Name) || ours.Contains(Base + ".dll") && BuiltOnIt(p.File)));
        }
        /// <summary>The Other Roles itself. In Rust it has no .NET classes any more, so it only changes over when no C# mod is left that was built against them.</summary>
        private const string Base = "TheOtherRoles";
        private static bool BuiltOnIt(string file) => References(file).Contains(Base);
        private List<(string File, string Name)> Plugins() => Directory.GetFiles(plugins, "*.dll", SearchOption.AllDirectories).Select(f => (f, AssemblyOf(f))).ToList();

        private string At(string path) => Path.Combine(plugins, path);
        private static string[] Lines(string file) => File.Exists(file) ? File.ReadAllLines(file) : Array.Empty<string>();

        private void Install(RustPackage package)
        {
            // Only what the player has: a mod that is not there in C# does not appear in Rust either. The file may have any name.
            var have = Plugins();
            var mods = package.Mods.Where(m => have.Any(h => h.Name == m.Assembly)).ToList();
            var stay = have.Where(h => h.Name != null && mods.All(m => m.Assembly != h.Name) && BuiltOnIt(h.File)).Select(h => h.Name).ToList();
            if (stay.Count > 0 && mods.RemoveAll(m => m.Assembly == Base) > 0) log($"The Other Roles stays in C#, these mods need it: {string.Join(", ", stay)}");
            var files = package.FilesFor(mods);
            state["active"] = "switching";
            state.Save();
            File.WriteAllLines(Installed, files.Select(f => f.Path));
            foreach (var (file, name) in have) if (mods.Any(m => m.Assembly == name)) Move(file, Path.Combine(original, Path.GetRelativePath(plugins, file)));
            foreach (var f in files)
            {
                if (File.Exists(At(f.Path))) Move(At(f.Path), Path.Combine(original, f.Path));   // somebody else's file with the same name
                Directory.CreateDirectory(Path.GetDirectoryName(At(f.Path))!);
                File.Copy(Path.Combine(package.Folder, f.Path), At(f.Path));
            }
            (state["active"], state["version"], state["mods"]) = ("rust", package.Version, string.Join(",", mods.Select(m => m.Guid)));
            log($"{mods.Count} mods changed over to Rust: {string.Join(", ", mods.Select(m => m.Name))}");
        }

        private void Restore()
        {
            var rust = Lines(Installed);
            foreach (string f in rust)
            {
                if (!File.Exists(At(f))) continue;
                // Put there by hand while Rust was active: that DLL is the player's wish and stays, the one from before is kept beside it.
                if (IsOurs(f)) File.Delete(At(f));
                else log($"{f} is not from the Rust version, it stays");
            }
            if (Directory.Exists(original))
                foreach (string file in Directory.GetFiles(original, "*", SearchOption.AllDirectories))
                {
                    string to = At(Path.GetRelativePath(original, file));
                    if (File.Exists(to)) Move(file, Path.Combine(bepInEx, "rust", "replaced", Path.GetRelativePath(original, file)));
                    else Move(file, to);
                }
            foreach (string folder in rust.Select(f => Path.GetDirectoryName(At(f))!).Distinct())
                if (Path.GetFullPath(folder) != Path.GetFullPath(plugins) && Directory.Exists(folder) && !Directory.EnumerateFileSystemEntries(folder).Any()) Directory.Delete(folder);
            File.Delete(Installed);
            (state["active"], state["version"], state["mods"], state["start"]) = ("", "", "", "");
            log("the original mods are back");
        }

        // The loader of a mod names TorRustHost, the C# mod does not. Native files and the host itself exist only in the Rust version.
        private bool IsOurs(string path)
        {
            if (path.Contains('/') || AssemblyOf(At(path)) is null or "TorRustHost") return true;
            try { return References(At(path)).Contains("TorRustHost"); }
            catch (BadImageFormatException) { return true; }
        }
        private static List<string> References(string file) => Mono.Cecil.AssemblyDefinition.ReadAssembly(new MemoryStream(File.ReadAllBytes(file))).MainModule.AssemblyReferences.Select(r => r.Name).ToList();

        private static string AssemblyOf(string file)
        {
            try { return AssemblyName.GetAssemblyName(file).Name; }
            catch (Exception e) when (e is BadImageFormatException or IOException or UnauthorizedAccessException) { return null; }
        }
        private static void Move(string from, string to)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(to)!);
            if (File.Exists(to)) File.Move(to, $"{to}.{Guid.NewGuid():N}.old");
            File.Move(from, to);
        }
    }
}
