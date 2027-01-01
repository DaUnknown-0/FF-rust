"""Texts that only the Rust side of Forgotten Fixes has (mods/ff/lobby/src/same_build.rs). ff_res.py puts them into the language tables.
The chat lines must stay under 100 characters with their values, the game cuts longer ones off."""
import ff_texts_tor, ff_texts_vanilla
KEYS = [f"uts.samebuild.{k}" for k in ["chat", "chat_mods", "blocked", "left_none", "left_other"]]
T = {
"en": ["Our mods now run in Rust ({0}). Update them in the Mod Manager and restart.", "Your mods differ from the host's: {0}", "The round cannot start yet, not the same version: {0}",
  "The host does not play our mods in Rust yet. They have to update in the Mod Manager first.", "The host plays {0}, you have {1}. Both need exactly the same version."],
"german": ["Unsere Mods laufen jetzt in Rust ({0}). Im Mod-Manager aktualisieren und neu starten.", "Deine Mods weichen vom Host ab: {0}", "Die Runde kann noch nicht starten, nicht dieselbe Version: {0}",
  "Der Host spielt unsere Mods noch nicht in Rust. Er muss zuerst im Mod-Manager aktualisieren.", "Der Host spielt mit {0}, du hast {1}. Beide brauchen exakt dieselbe Version."],
"french": ["Nos mods tournent maintenant en Rust ({0}). Mets-les à jour dans le Mod Manager.", "Tes mods diffèrent de ceux de l'hôte : {0}", "La partie ne peut pas encore commencer, version différente : {0}",
  "L'hôte ne joue pas encore avec nos mods en Rust. Il doit d'abord les mettre à jour dans le Mod Manager.", "L'hôte joue en {0}, tu as {1}. Il faut exactement la même version."],
"spanish": ["Nuestros mods ahora usan Rust ({0}). Actualízalos en el Mod Manager y reinicia.", "Tus mods difieren de los del host: {0}", "La partida aún no puede empezar, versión distinta: {0}",
  "El host aún no usa nuestros mods en Rust. Primero tiene que actualizarlos en el Mod Manager.", "El host usa {0}, tú tienes {1}. Hace falta exactamente la misma versión."],
"italian": ["Le nostre mod ora girano in Rust ({0}). Aggiornale nel Mod Manager e riavvia.", "Le tue mod sono diverse da quelle dell'host: {0}", "La partita non può ancora iniziare, versione diversa: {0}",
  "L'host non usa ancora le nostre mod in Rust. Deve prima aggiornarle nel Mod Manager.", "L'host usa {0}, tu hai {1}. Serve esattamente la stessa versione."],
"dutch": ["Onze mods draaien nu in Rust ({0}). Werk ze bij in de Mod Manager en herstart.", "Je mods wijken af van die van de host: {0}", "De ronde kan nog niet starten, niet dezelfde versie: {0}",
  "De host speelt onze mods nog niet in Rust. Die moet ze eerst bijwerken in de Mod Manager.", "De host speelt met {0}, jij hebt {1}. Beide moeten precies dezelfde versie zijn."],
"portuguese": ["Os nossos mods correm agora em Rust ({0}). Atualiza-os no Mod Manager e reinicia.", "Os teus mods diferem dos do host: {0}", "A ronda ainda não pode começar, versão diferente: {0}",
  "O host ainda não usa os nossos mods em Rust. Primeiro tem de os atualizar no Mod Manager.", "O host usa {0}, tu tens {1}. É preciso exatamente a mesma versão."],
"brazilian": ["Nossos mods agora rodam em Rust ({0}). Atualize no Mod Manager e reinicie.", "Seus mods são diferentes dos do host: {0}", "A partida ainda não pode começar, versão diferente: {0}",
  "O host ainda não usa nossos mods em Rust. Primeiro ele precisa atualizar no Mod Manager.", "O host usa {0}, você tem {1}. É preciso exatamente a mesma versão."],
"russian": ["Наши моды теперь на Rust ({0}). Обнови их в Mod Manager и перезапусти игру.", "Твои моды отличаются от модов хоста: {0}", "Раунд пока нельзя начать, разные версии: {0}",
  "Хост ещё не играет с нашими модами на Rust. Сначала ему нужно обновить их в Mod Manager.", "У хоста {0}, у тебя {1}. Нужна точно такая же версия."],
"uk": ["Наші моди тепер на Rust ({0}). Онови їх у Mod Manager і перезапусти гру.", "Твої моди відрізняються від модів хоста: {0}", "Раунд ще не можна почати, різні версії: {0}",
  "Хост ще не грає з нашими модами на Rust. Спершу він має оновити їх у Mod Manager.", "У хоста {0}, у тебе {1}. Потрібна точно така сама версія."],
"pl": ["Nasze mody działają teraz w Rust ({0}). Zaktualizuj je w Mod Managerze.", "Twoje mody różnią się od modów hosta: {0}", "Runda nie może się jeszcze zacząć, inna wersja: {0}",
  "Host nie gra jeszcze z naszymi modami w Rust. Najpierw musi je zaktualizować w Mod Managerze.", "Host gra na {0}, ty masz {1}. Potrzebna jest dokładnie ta sama wersja."],
"cs": ["Naše mody teď běží v Rustu ({0}). Aktualizuj je v Mod Manageru a restartuj.", "Tvoje mody se liší od modů hostitele: {0}", "Kolo ještě nemůže začít, jiná verze: {0}",
  "Hostitel ještě nehraje s našimi mody v Rustu. Nejdřív je musí aktualizovat v Mod Manageru.", "Hostitel hraje {0}, ty máš {1}. Je potřeba přesně stejná verze."],
"hu": ["A modjaink már Rustban futnak ({0}). Frissítsd őket a Mod Managerben.", "A modjaid eltérnek a hostétól: {0}", "A kör még nem indulhat, eltérő verzió: {0}",
  "A host még nem a Rustos modjainkkal játszik. Előbb frissítenie kell őket a Mod Managerben.", "A host verziója {0}, a tiéd {1}. Pontosan ugyanaz a verzió kell."],
"ro": ["Modurile noastre rulează acum în Rust ({0}). Actualizează-le în Mod Manager.", "Modurile tale diferă de ale gazdei: {0}", "Runda nu poate începe încă, versiune diferită: {0}",
  "Gazda nu joacă încă modurile noastre în Rust. Mai întâi trebuie să le actualizeze în Mod Manager.", "Gazda joacă {0}, tu ai {1}. Este nevoie de exact aceeași versiune."],
"tr": ["Modlarımız artık Rust ile çalışıyor ({0}). Mod Manager'da güncelle, yeniden başlat.", "Modların hosttan farklı: {0}", "Tur henüz başlayamaz, sürüm farklı: {0}",
  "Host modlarımızın Rust sürümüyle henüz oynamıyor. Önce Mod Manager'da güncellemesi gerekiyor.", "Host {0} ile oynuyor, sende {1} var. Tam olarak aynı sürüm gerekli."],
"sv": ["Våra moddar körs nu i Rust ({0}). Uppdatera dem i Mod Manager och starta om.", "Dina moddar skiljer sig från värdens: {0}", "Rundan kan inte börja än, inte samma version: {0}",
  "Värden kör inte våra moddar i Rust än. De måste först uppdateras i Mod Manager.", "Värden kör {0}, du har {1}. Det måste vara exakt samma version."],
"fi": ["Modimme toimivat nyt Rustilla ({0}). Päivitä ne Mod Managerissa.", "Modisi eroavat isännän modeista: {0}", "Kierros ei voi vielä alkaa, eri versio: {0}",
  "Isäntä ei vielä pelaa Rust-modeillamme. Ne on ensin päivitettävä Mod Managerissa.", "Isännällä on {0}, sinulla {1}. Tarvitaan täsmälleen sama versio."],
"id": ["Mod kami kini berjalan dengan Rust ({0}). Perbarui di Mod Manager lalu mulai ulang.", "Mod kamu berbeda dari host: {0}", "Ronde belum bisa dimulai, versi berbeda: {0}",
  "Host belum memakai mod kami versi Rust. Host harus memperbaruinya dulu di Mod Manager.", "Host memakai {0}, kamu {1}. Versinya harus persis sama."],
"filipino": ["Sa Rust na tumatakbo ang mods namin ({0}). I-update sa Mod Manager at mag-restart.", "Iba ang mods mo sa host: {0}", "Hindi pa makakapagsimula, magkaiba ang bersyon: {0}",
  "Hindi pa gamit ng host ang mods namin sa Rust. Kailangan muna niyang mag-update sa Mod Manager.", "Gamit ng host ang {0}, sa iyo ay {1}. Dapat eksaktong pareho ang bersyon."],
"irish": ["Tá ár modhanna i Rust anois ({0}). Nuashonraigh iad sa Mod Manager agus atosaigh.", "Tá do mhodanna difriúil leis an óstach: {0}", "Ní féidir tosú fós, leagan difriúil: {0}",
  "Níl an t-óstach ag imirt lenár modhanna i Rust fós. Caithfear iad a nuashonrú sa Mod Manager ar dtús.", "Tá {0} ag an óstach, tá {1} agatsa. Teastaíonn an leagan ceannann céanna."],
"vi": ["Mod của chúng tôi nay chạy bằng Rust ({0}). Cập nhật trong Mod Manager rồi mở lại.", "Mod của bạn khác với chủ phòng: {0}", "Chưa thể bắt đầu, khác phiên bản: {0}",
  "Chủ phòng chưa dùng bản Rust của các mod. Chủ phòng cần cập nhật trong Mod Manager trước.", "Chủ phòng dùng {0}, bạn dùng {1}. Cần đúng cùng một phiên bản."],
"japanese": ["このModはRust版 ({0}) になりました。Mod Managerで更新して再起動してください。", "Modがホストと違います: {0}", "まだ開始できません。バージョンが違います: {0}",
  "ホストはまだRust版のModを使っていません。先にホストがMod Managerで更新する必要があります。", "ホストは {0}、あなたは {1} です。完全に同じバージョンが必要です。"],
"korean": ["모드가 이제 Rust 버전({0})입니다. Mod Manager에서 업데이트하고 다시 시작하세요.", "모드가 호스트와 다릅니다: {0}", "아직 시작할 수 없습니다. 버전이 다릅니다: {0}",
  "호스트가 아직 Rust 버전 모드를 쓰지 않습니다. 먼저 호스트가 Mod Manager에서 업데이트해야 합니다.", "호스트는 {0}, 당신은 {1}입니다. 정확히 같은 버전이어야 합니다."],
"schinese": ["我们的模组现已改用 Rust({0})。请在 Mod Manager 中更新并重启。", "你的模组与房主不同:{0}", "暂时无法开始,版本不同:{0}",
  "房主尚未使用 Rust 版模组。房主需要先在 Mod Manager 中更新。", "房主使用 {0},你使用 {1}。必须是完全相同的版本。"],
"tchinese": ["我們的模組現已改用 Rust({0})。請在 Mod Manager 中更新並重新啟動。", "你的模組與房主不同:{0}", "暫時無法開始,版本不同:{0}",
  "房主尚未使用 Rust 版模組。房主需要先在 Mod Manager 中更新。", "房主使用 {0},你使用 {1}。必須是完全相同的版本。"],
}
T["latam"] = T["spanish"]
def add(code, table):
    for k in [k for k in table if k.startswith("uts.modmanagerui.rust_")]: del table[k]     # the way from C# to Rust, only the C# mod shows it
    assert len(T[code][0].format("1.10.0.123")) <= 100, code
    table.update(zip(KEYS, T[code], strict=True))
    for own in (ff_texts_vanilla, ff_texts_tor): table.update(zip(own.KEYS, own.T[code], strict=True))
