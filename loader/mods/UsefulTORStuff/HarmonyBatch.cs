// Copyright (C) 2026 DaUnknown-0, GPL-3.0-or-later.
// Unchanged from the C# mod but for more names in InGame. It has to stay .NET: it hangs inside HarmonyX and serves the C# mods. A method that many patches hit
// is built once per PatchAll, and patches on in-game classes only from the main menu on. Whoever loads first installs it.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Reflection;
using HarmonyLib;

namespace UsefulTORStuff {

    internal static class HarmonyBatch {
        private const string Key = "TORMods.HarmonyBatch";
        private const long SliceMs = 15;
        private static int depth;
        private static bool lateOpen;
        private static readonly List<MethodBase> pending = new List<MethodBase>();
        private static readonly HashSet<MethodBase> pendingSet = new HashSet<MethodBase>();
        private static readonly List<MethodBase> late = new List<MethodBase>();
        private static readonly HashSet<MethodBase> lateSet = new HashSet<MethodBase>();
        private static MethodInfo updateWrapper, addReplacement, toPatchInfo;
        private static Action<string> log;
        private static int batches, recorded, built, lateBuilt;
        private static long lateMs;
        private static bool sliceRunning;
        private static bool building;
        private static bool menuSeen;
        private static readonly HashSet<string> InGame = new HashSet<string>(StringComparer.Ordinal) {
            "PlayerControl", "PlayerPhysics", "CustomNetworkTransform", "MeetingHud", "PlayerVoteArea", "ShipStatus",
            "HudManager", "Vent", "VentButton", "IntroCutscene", "ExileController", "AirshipExileController",
            "MapBehaviour", "MapRoom", "MapConsole", "Console", "SystemConsole", "KillButton", "ReportButton", "UseButton",
            "SabotageButton", "AbilityButton", "PetButton", "EndGameManager", "GameStartManager", "LobbyBehaviour",
            "LobbyViewSettingsPane", "ChatController", "ChatBubble", "KeyboardJoystick", "ScreenJoystick", "DeadBody",
            "SpawnInMinigame", "TaskPanelBehaviour", "ProgressTracker", "PlayerTask", "NormalPlayerTask", "SabotageTask",
            "ReactorSystemType", "SwitchSystem", "HudOverrideSystemType", "LifeSuppSystemType", "SabotageSystemType",
            "DoorsSystemType", "MovingPlatformBehaviour", "Ladder", "ZiplineBehaviour", "PlainDoor", "MushroomWallDoor",
            "LogicGameFlowNormal", "LogicGameFlowHnS", "ShapeshifterPanel", "OverlayKillAnimation", "KillOverlay",
            "RPCProcedure", "PlayerControlFixedUpdatePatch", "RoleManagerSelectRolesPatch", "CustomButton",
            "MeetingCalculateVotesPatch", "HudManagerUpdatePatch", "MeetingHudPatch", "ExileControllerPatch",
            "IntroCutsceneOnDestroyPatch", "EndGamePatch", "OnGameEndPatch",
            // classes of The Other Roles that only work in a lobby or a round
            "Bloodytrail", "Bomb", "Camouflager", "ChatCommands", "CheckEndCriteriaPatch", "CustomMessage", "DebugManager",
            "ExileControllerWrapUpPatch", "GameStartManagerPatch", "Guesser", "HandleGuesser", "Helpers", "HudManagerStartPatch",
            "IntroPatch", "JackInTheBox", "MapBehaviourPatch", "MapUtilities", "Morphling", "Portal", "PropHunt", "RoleDraft",
            "RoleInfo", "ShipStatusPatch", "Snitch", "Spy", "SurveillanceMinigamePatch", "Trap", "Trickster", "Yoyo",
        };

        internal static void Install(bool enabled, Action<string> logger) {
            var d = AppDomain.CurrentDomain;
            if (d.GetData(Key) != null) return;
            d.SetData(Key, enabled ? "on" : "off");
            if (!enabled) return;
            log = logger;
            try {
                var asm = typeof(Harmony).Assembly;
                updateWrapper = AccessTools.Method(asm.GetType("HarmonyLib.PatchFunctions"), "UpdateWrapper");
                var pm = asm.GetType("HarmonyLib.Public.Patching.PatchManager");
                addReplacement = AccessTools.Method(pm, "AddReplacementOriginal");
                toPatchInfo = AccessTools.Method(pm, "ToPatchInfo", new[] { typeof(MethodBase) });
                var patchAll1 = AccessTools.Method(typeof(Harmony), nameof(Harmony.PatchAll), new[] { typeof(Assembly) });
                if (updateWrapper == null || addReplacement == null || toPatchInfo == null || patchAll1 == null) {
                    log?.Invoke("HarmonyX internals not found, patches apply one by one.");
                    return;
                }
                var self = new Harmony("tormods.harmonybatch");
                self.Patch(updateWrapper, prefix: new HarmonyMethod(typeof(HarmonyBatch), nameof(UpdateWrapperPrefix)) { priority = Priority.First });
                self.Patch(addReplacement, prefix: new HarmonyMethod(typeof(HarmonyBatch), nameof(AddReplacementPrefix)) { priority = Priority.First });
                var enter = new HarmonyMethod(typeof(HarmonyBatch), nameof(Enter)) { priority = Priority.First };
                var leave = new HarmonyMethod(typeof(HarmonyBatch), nameof(Leave)) { priority = Priority.Last };
                self.Patch(patchAll1, prefix: enter, finalizer: leave);
                var force = new HarmonyMethod(typeof(HarmonyBatch), nameof(ForceLate)) { priority = Priority.First };
                int hooks = 0;
                foreach (var m in typeof(UnityEngine.SceneManagement.SceneManager).GetMethods(BindingFlags.Public | BindingFlags.Static)) {
                    if (m.Name != "LoadScene" && m.Name != "LoadSceneAsync") continue;
                    try { self.Patch(m, prefix: force); hooks++; } catch { }
                }
                foreach (var m in typeof(InnerNet.InnerNetClient).GetMethods(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.DeclaredOnly)) {
                    if (m.Name != "Connect" && m.Name != "CoConnect") continue;
                    try { self.Patch(m, prefix: force); hooks++; } catch { }
                }
                var joined = AccessTools.Method(typeof(AmongUsClient), nameof(AmongUsClient.OnGameJoined));
                if (joined != null) { try { self.Patch(joined, prefix: force); } catch { } }
                var menuStart = AccessTools.Method(typeof(MainMenuManager), nameof(MainMenuManager.Start));
                if (hooks > 0 && menuStart != null) {
                    self.Patch(menuStart, postfix: new HarmonyMethod(typeof(HarmonyBatch), nameof(MenuPostfix)));
                    lateOpen = true;
                }
                log?.Invoke($"patched methods are built once per PatchAll{(lateOpen ? ", in-game classes from the main menu on" : "")}.");
            } catch (Exception e) {
                depth = 0;
                lateOpen = false;
                log?.Invoke("install failed, patches apply one by one: " + e.Message);
            }
        }

        private static bool IsInGame(MethodBase m) {
            var t = m.DeclaringType;
            while (t != null && t.DeclaringType != null) t = t.DeclaringType;
            if (t == null) return false;
            return InGame.Contains(t.Name) || t.Name.EndsWith("Minigame", StringComparison.Ordinal);
        }

        private static void Enter() => depth++;
        private static Exception Leave(Exception __exception) {
            if (depth > 0 && --depth == 0) Flush();
            return __exception;
        }
        private static bool UpdateWrapperPrefix(MethodBase original, ref MethodInfo __result) {
            if (original == null || building) return true;
            TorRust.Steady.Keep(original);
            if (lateOpen && IsInGame(original)) {
                if (lateSet.Add(original)) late.Add(original);
                pendingSet.Remove(original);
                recorded++;
                __result = null;
                return false;
            }
            if (depth == 0) return true;
            if (pendingSet.Add(original)) pending.Add(original);
            recorded++;
            __result = null;
            return false;
        }
        private static bool AddReplacementPrefix(MethodInfo replacement) => replacement != null;

        private static bool Build(MethodBase m) {
            building = true;
            try {
                var info = toPatchInfo.Invoke(null, new object[] { m });
                var rep = updateWrapper.Invoke(null, new object[] { m, info }) as MethodInfo;
                if (rep != null) addReplacement.Invoke(null, new object[] { m, rep });
                return true;
            } catch (Exception e) {
                log?.Invoke($"building {m.DeclaringType?.Name}.{m.Name} failed: {(e.InnerException ?? e).Message}");
                return false;
            } finally {
                building = false;
                TorRust.Wrapping.Forget(m);
            }
        }

        private static void Flush() {
            if (pending.Count == 0) return;
            var sw = Stopwatch.StartNew();
            var list = pending.ToArray();
            pending.Clear();
            pendingSet.Clear();
            foreach (var m in list) if (!lateSet.Contains(m) && Build(m)) built++;
            batches++;
            log?.Invoke($"PatchAll #{batches}: {list.Length} method(s) built once ({sw.ElapsedMilliseconds} ms); so far {recorded} patch operations -> {built} builds, {late.Count} in-game method(s) waiting.");
        }
        private static void MenuPostfix(MainMenuManager __instance) {
            menuSeen = true;
            if (!lateOpen || sliceRunning || late.Count == 0) return;
            sliceRunning = true;
            TorRust.Wrapping.Heap("before the in-game methods");
            log?.Invoke($"main menu: building {late.Count} in-game method(s) a few per frame.");
            BepInEx.Unity.IL2CPP.Utils.MonoBehaviourExtensions.StartCoroutine(__instance, Slices());
        }
        private static bool LoginDone() {
            try { return EOSManager.InstanceExists && EOSManager.Instance.HasFinishedLoginFlow(); } catch { return true; }
        }

        private static IEnumerator Slices() {
            var wait = Stopwatch.StartNew();
            while (lateOpen && !LoginDone() && wait.ElapsedMilliseconds < 20000) yield return null;
            while (lateOpen && late.Count > 0) {
                var sw = Stopwatch.StartNew();
                while (late.Count > 0 && sw.ElapsedMilliseconds < SliceMs) BuildOneLate();
                yield return null;
            }
            if (lateOpen) Close("main menu");
        }

        private static void BuildOneLate() {
            var m = late[late.Count - 1];
            late.RemoveAt(late.Count - 1);
            lateSet.Remove(m);
            var sw = Stopwatch.StartNew();
            if (Build(m)) lateBuilt++;
            lateMs += sw.ElapsedMilliseconds;
        }
        private static void ForceLate() {
            if (!lateOpen || !menuSeen) return;
            int left = late.Count;
            var sw = Stopwatch.StartNew();
            while (late.Count > 0) BuildOneLate();
            Close(left > 0 ? $"scene load ({left} built at once in {sw.ElapsedMilliseconds} ms)" : "scene load");
        }

        private static void Close(string why) {
            lateOpen = false;
            TorRust.Wrapping.Heap("after the in-game methods");
            TorRust.Wrapping.Tidy();
            log?.Invoke($"in-game methods done ({why}): {lateBuilt} built after the main menu, {lateMs} ms in all.");
        }
    }
}
