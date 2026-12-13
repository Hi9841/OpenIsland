use crate::Island;
use std::{collections::HashMap, sync::LazyLock};

pub const NAMES: [&str; 17] = [
    "English",
    "Español",
    "Français",
    "Deutsch",
    "עברית",
    "العربية",
    "Italiano",
    "Português",
    "日本語",
    "中文",
    "한국어",
    "हिन्दी",
    "Nederlands",
    "Русский",
    "Polski",
    "Türkçe",
    "Українська",
];
static MESSAGES: LazyLock<HashMap<String, Vec<&'static str>>> = LazyLock::new(|| {
    CATALOG
        .lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let fields: Vec<_> = line.split('|').collect();
            (fields[0].to_ascii_lowercase(), fields)
        })
        .collect()
});

impl Island {
    pub fn tr<'a>(&self, key: &'a str) -> &'a str {
        let locale = self.desk.settings.locale;
        if locale == 0 {
            return key;
        }
        MESSAGES
            .get(&key.to_ascii_lowercase())
            .and_then(|fields| fields.get(locale))
            .copied()
            .unwrap_or(key)
    }
}

const CATALOG: &str = r#"
Home|Inicio|Accueil|Start|בית|الرئيسية|Inizio|Início|ホーム|主页|홈|होम|Start|Домой|Start|Ana|Дім
Timer|Reloj|Minut.|Timer|טיימר|مؤقت|Timer|Timer|タイマー|计时器|타이머|टाइमर|Timer|Таймер|Minutnik|Sayaç|Таймер
Widgets|Widgets|Widgets|Widgets|יישומונים|أدوات|Widget|Widgets|ウィジェット|小组件|위젯|विजेट|Widgets|Виджеты|Widżety|Araçlar|Віджети
Clipboard|Historial|Papiers|Ablage|לוח העתקה|الحافظة|Appunti|Cópias|コピー履歴|剪贴板|클립보드|क्लिपबोर्ड|Klembord|Буфер|Schowek|Pano|Буфер
Files|Arch.|Docs|Dateien|קבצים|ملفات|File|Arq.|ファイル|文件|파일|फ़ाइलें|Files|Файлы|Pliki|Dosya|Файли
Agents|Agentes|Agents|Agenten|סוכנים|وكلاء|Agenti|Agentes|エージェント|智能体|에이전트|एजेंट|Agenten|Агенты|Agenci|Ajanlar|Агенти
Tools|Útiles|Outils|Tools|כלים|أدوات|Utilità|Tools|ツール|工具|도구|टूल|Tools|Ещё|Opcje|Ekler|Засоби
Settings|Ajustes|Réglages|Einstellungen|הגדרות|الإعدادات|Impostazioni|Ajustes|設定|设置|설정|सेटिंग|Instellingen|Настройки|Ustawienia|Ayarlar|Параметри
Search|Buscar|Recherche|Suche|חיפוש|بحث|Cerca|Buscar|検索|搜索|검색|खोज|Zoeken|Поиск|Szukaj|Ara|Пошук
Customize|Personalizar|Personnaliser|Anpassen|התאמה אישית|تخصيص|Personalizza|Personalizar|カスタマイズ|自定义|맞춤 설정|अनुकूलन|Aanpassen|Настроить|Dostosuj|Özelleştir|Змінити
Language|Idioma|Langue|Sprache|שפה|اللغة|Lingua|Idioma|言語|语言|언어|भाषा|Taal|Язык|Język|Dil|Мова
Appearance|Apariencia|Apparence|Aussehen|מראה|المظهر|Aspetto|Aparência|外観|外观|모양|रूप|Uiterlijk|Вид|Wygląd|Görünüm|Вигляд
Dark|Oscuro|Sombre|Dunkel|כהה|داكن|Scuro|Escuro|ダーク|深色|어둡게|गहरा|Donker|Тёмная|Ciemny|Koyu|Темна
Light|Claro|Clair|Hell|בהיר|فاتح|Chiaro|Claro|ライト|浅色|밝게|हल्का|Licht|Светлая|Jasny|Açık|Світла
Motion|Movimiento|Animation|Bewegung|תנועה|الحركة|Movimento|Movimento|動き|动画|모션|गति|Beweging|Анимация|Ruch|Hareket|Рух
Full|Todo|Complet|Voll|מלאה|كامل|Pieno|Total|フル|完整|전체|पूर्ण|Volledig|Полная|Pełny|Tam|Повна
Balanced|Normal|Équilibré|Normal|מאוזנת|متوازن|Normale|Normal|標準|平衡|균형|संतुलित|Normaal|Средняя|Średni|Dengeli|Середня
Minimal|Mínimo|Réduit|Minimal|מזערית|قليل|Minimo|Mínimo|最小|最少|최소|न्यूनतम|Minimaal|Малая|Mały|Düşük|Мала
Still|Sin mov.|Aucun|Aus|ללא|ثابت|Fermo|Parado|なし|关闭|없음|बंद|Uit|Нет|Brak|Kapalı|Без руху
Open on hover|Abrir al pasar el cursor|Ouvrir au survol|Bei Mauszeiger öffnen|פתיחה בריחוף|فتح عند المرور|Apri al passaggio|Abrir ao apontar|ホバーで開く|悬停打开|마우스로 열기|होवर पर खोलें|Open bij aanwijzen|Открыть при наведении|Otwórz po wskazaniu|Üzerine gelince aç|Відкрити при наведенні
Hide in full screen|Ocultar en pantalla completa|Masquer en plein écran|Im Vollbild ausblenden|הסתרה במסך מלא|إخفاء في ملء الشاشة|Nascondi a schermo intero|Ocultar em tela cheia|全画面で隠す|全屏隐藏|전체 화면에서 숨기기|पूर्ण स्क्रीन में छिपाएँ|Verberg bij volledig scherm|Скрыть в полноэкранном режиме|Ukryj na pełnym ekranie|Tam ekranda gizle|Ховати на повному екрані
Keyboard shortcuts|Atajos|Raccourcis|Tastenkürzel|קיצורי מקשים|الاختصارات|Scorciatoie|Atalhos|ショートカット|快捷键|단축키|शॉर्टकट|Sneltoetsen|Горячие клавиши|Skróty|Kısayollar|Комбінації клавіш
Toggle island|Alternar isla|Afficher / masquer|Insel umschalten|הצגת האי|تبديل الجزيرة|Mostra isola|Alternar ilha|表示切替|切换灵动岛|표시 전환|द्वीप दिखाएँ|Eiland tonen|Показать остров|Pokaż wyspę|Adayı aç/kapat|Показати острів
Find apps|Buscar apps|Chercher une appli|Apps suchen|חיפוש יישומים|بحث عن تطبيقات|Cerca app|Buscar apps|アプリ検索|查找应用|앱 찾기|ऐप खोजें|Apps zoeken|Найти приложение|Znajdź aplikację|Uygulama bul|Знайти додаток
Play or pause|Reproducir / pausa|Lecture / pause|Start / Pause|ניגון או השהיה|تشغيل أو إيقاف|Riproduci / pausa|Tocar / pausar|再生・一時停止|播放或暂停|재생 / 일시정지|चलाएँ या रोकें|Afspelen / pauze|Пуск / пауза|Graj / pauza|Çal / duraklat|Пуск / пауза
Start focus|Iniciar enfoque|Se concentrer|Fokus starten|התחלת מיקוד|بدء التركيز|Avvia focus|Iniciar foco|集中を開始|开始专注|집중 시작|फोकस शुरू|Focus starten|Начать фокус|Rozpocznij skupienie|Odaklan|Почати фокус
Restore defaults|Restablecer|Réinitialiser|Zurücksetzen|איפוס הגדרות|استعادة الإعدادات|Ripristina|Restaurar|初期設定に戻す|恢复默认值|기본값 복원|डिफ़ॉल्ट करें|Herstellen|Сброс настроек|Przywróć domyślne|Sıfırla|Скинути
Quit OpenIsland|Salir de OpenIsland|Quitter OpenIsland|OpenIsland beenden|יציאה|خروج|Esci|Sair|終了|退出|종료|बाहर निकलें|Afsluiten|Выход|Zamknij|Çıkış|Вийти
Focus|Enfoque|Focus|Fokus|מיקוד|تركيز|Focus|Foco|集中|专注|집중|फोकस|Focus|Фокус|Skupienie|Odak|Фокус
Stopwatch|Cronómetro|Chronomètre|Stoppuhr|שעון עצר|ساعة إيقاف|Cronometro|Cronômetro|ストップウォッチ|秒表|초시계|स्टॉपवॉच|Stopwatch|Секундомер|Stoper|Kronometre|Секундомір
Minutes|Minutos|Minutes|Minuten|דקות|دقائق|Minuti|Minutos|分|分钟|분|मिनट|Minuten|Минуты|Minuty|Dakika|Хвилини
Alarms|Alarmas|Alarmes|Wecker|התראות|منبهات|Sveglie|Alarmes|アラーム|闹钟|알람|अलार्म|Wekkers|Будильники|Alarmy|Alarmlar|Будильники
Start|Iniciar|Démarrer|Start|התחלה|ابدأ|Avvia|Iniciar|開始|开始|시작|शुरू|Start|Старт|Start|Başlat|Пуск
Pause|Pausa|Pause|Pause|השהיה|إيقاف|Pausa|Pausar|一時停止|暂停|일시정지|रोकें|Pauze|Пауза|Pauza|Duraklat|Пауза
Resume|Continuar|Reprendre|Fortsetzen|המשך|متابعة|Riprendi|Retomar|再開|继续|계속|जारी रखें|Hervatten|Продолжить|Wznów|Sürdür|Відновити
Reset|Reiniciar|Réinit.|Zurück|איפוס|تصفير|Azzera|Zerar|リセット|重置|초기화|रीसेट|Herstel|Сброс|Reset|Sıfırla|Скинути
Set|Fijar|Régler|Setzen|קבע|ضبط|Imposta|Definir|設定|设定|설정|सेट|Stel in|Задать|Ustaw|Ayarla|Задати
Set alarm|Crear alarma|Régler alarme|Wecker stellen|קביעת התראה|ضبط منبه|Imposta sveglia|Criar alarme|アラーム設定|设置闹钟|알람 설정|अलार्म लगाएँ|Wekker zetten|Поставить|Ustaw alarm|Alarm kur|Встановити
Cancel|Cancelar|Annuler|Abbrechen|ביטול|إلغاء|Annulla|Cancelar|キャンセル|取消|취소|रद्द|Annuleren|Отмена|Anuluj|İptal|Скасувати
Mode|Modo|Mode|Modus|מצב|الوضع|Modalità|Modo|モード|模式|모드|मोड|Modus|Режим|Tryb|Mod|Режим
Play|Reproducir|Lire|Start|נגן|تشغيل|Riproduci|Tocar|再生|播放|재생|चलाएँ|Speel|Пуск|Graj|Oynat|Пуск
Previous|Anterior|Précédent|Zurück|הקודם|السابق|Indietro|Anterior|前へ|上一首|이전|पिछला|Vorige|Назад|Wstecz|Önceki|Назад
Next|Siguiente|Suivant|Weiter|הבא|التالي|Avanti|Próxima|次へ|下一首|다음|अगला|Volgende|Далее|Dalej|Sonraki|Далі
Playback|Reproducción|Lecture|Wiedergabe|ניגון|تشغيل|Riproduzione|Reprodução|再生|播放|재생|प्लेबैक|Afspelen|Музыка|Odtwarzanie|Oynatma|Відтворення
Lyrics|Letra|Paroles|Text|מילים|كلمات|Testo|Letra|歌詞|歌词|가사|बोल|Tekst|Текст|Tekst|Sözler|Текст
Clock|Reloj|Heure|Uhr|שעון|ساعة|Ora|Hora|時計|时钟|시계|घड़ी|Klok|Часы|Zegar|Saat|Час
Calendar|Fecha|Date|Datum|תאריך|تاريخ|Data|Data|日付|日历|달력|तिथि|Datum|Дата|Data|Tarih|Дата
System|Sistema|Syst.|System|מערכת|نظام|Sistema|Sistema|システム|系统|시스템|सिस्टम|Syst.|Сист.|System|Sistem|Сист.
We couldn't find lyrics for this one|No encontramos la letra de esta canción|Paroles introuvables pour ce titre|Kein Songtext gefunden|לא מצאנו מילים לשיר הזה|لم نجد كلمات هذه الأغنية|Testo non trovato per questo brano|Não encontramos a letra desta música|この曲の歌詞が見つかりませんでした|未找到这首歌的歌词|이 곡의 가사를 찾을 수 없어요|इस गाने के बोल नहीं मिले|Geen tekst gevonden voor dit nummer|Текст этой песни не найден|Nie znaleźliśmy tekstu tego utworu|Bu şarkının sözlerini bulamadık|Текст цієї пісні не знайдено
No media playing|Sin reproducción|Aucune lecture|Keine Wiedergabe|אין מדיה|لا توجد وسائط|Nessun brano|Sem reprodução|停止中|未在播放|재생 없음|मीडिया नहीं|Geen media|Нет музыки|Brak muzyki|Medya yok|Немає музики
Back|Atrás|Retour|Zurück|חזרה|رجوع|Prima|Voltar|戻る|返回|뒤로|पीछे|Terug|Назад|Wróć|Geri|Назад
More|Más|Plus|Mehr|עוד|المزيد|Altro|Mais|次|更多|더보기|और|Meer|Ещё|Więcej|İleri|Ще
Tasks|Tareas|Tâches|Aufgaben|משימות|مهام|Attività|Tarefas|タスク|任务|작업|कार्य|Taken|Задачи|Zadania|Görevler|Завдання
Events|Eventos|Événements|Termine|אירועים|أحداث|Eventi|Eventos|予定|事件|일정|घटनाएँ|Afspraken|События|Wydarzenia|Etkinlikler|Події
Notes|Notas|Notes|Notizen|פתקים|ملاحظات|Note|Notas|ノート|笔记|메모|नोट्स|Notities|Заметки|Notatki|Notlar|Нотатки
Add|Añadir|Ajouter|Neu|הוספה|إضافة|Aggiungi|Adicionar|追加|添加|추가|जोड़ें|Toevoegen|Добавить|Dodaj|Ekle|Додати
Edit|Editar|Modifier|Ändern|עריכה|تعديل|Modifica|Editar|編集|编辑|수정|बदलें|Wijzig|Правка|Edytuj|Düzenle|Зміни
Remove|Quitar|Retirer|Entfernen|הסרה|إزالة|Rimuovi|Retirar|削除|移除|제거|हटाएँ|Wissen|Удалить|Usuń|Kaldır|Вилучити
Save|Guardar|Sauver|Sichern|שמירה|حفظ|Salva|Salvar|保存|保存|저장|सहेजें|Bewaar|Сохранить|Zapisz|Kaydet|Зберегти
New task|Nueva tarea|Nouvelle tâche|Neue Aufgabe|משימה חדשה|مهمة جديدة|Nuova attività|Nova tarefa|新しいタスク|新任务|새 작업|नया कार्य|Nieuwe taak|Новая задача|Nowe zadanie|Yeni görev|Нове завдання
Event and time|Evento y hora|Événement et heure|Termin und Zeit|אירוע ושעה|الحدث والوقت|Evento e ora|Evento e hora|予定と時刻|事件和时间|일정 및 시간|घटना और समय|Afspraak en tijd|Событие и время|Wydarzenie i czas|Etkinlik ve saat|Подія і час
No tasks|Sin tareas|Aucune tâche|Keine Aufgaben|אין משימות|لا مهام|Nessuna attività|Sem tarefas|タスクなし|暂无任务|작업 없음|कोई कार्य नहीं|Geen taken|Нет задач|Brak zadań|Görev yok|Немає завдань
No events|Sin eventos|Aucun événement|Keine Termine|אין אירועים|لا أحداث|Nessun evento|Sem eventos|予定なし|暂无事件|일정 없음|कोई घटना नहीं|Geen afspraken|Нет событий|Brak wydarzeń|Etkinlik yok|Немає подій
File shelf|Archivos|Fichiers|Dateiablage|מדף קבצים|رف الملفات|File|Arquivos|ファイル|文件架|파일 선반|फ़ाइलें|Bestanden|Файлы|Pliki|Dosyalar|Файли
Add files|Añadir|Ajouter|Hinzufügen|הוספת קבצים|إضافة ملفات|Aggiungi|Adicionar|追加|添加文件|추가|फ़ाइल जोड़ें|Toevoegen|Добавить|Dodaj pliki|Dosya ekle|Додати
Drop files here|Suelta archivos aquí|Déposer ici|Dateien hier ablegen|גרור קבצים לכאן|أفلت الملفات هنا|Rilascia qui|Solte arquivos aqui|ここにドロップ|拖放文件|파일 놓기|फ़ाइल यहाँ छोड़ें|Sleep hierheen|Перетащите файлы|Upuść pliki|Buraya bırakın|Перетягніть файли
All|Todo|Tout|Alle|הכול|الكل|Tutti|Tudo|すべて|全部|전체|सभी|Alles|Все|Wszystko|Tümü|Усі
Text|Texto|Texte|Text|טקסט|نص|Testo|Texto|テキスト|文本|텍스트|पाठ|Tekst|Текст|Tekst|Metin|Текст
Images|Fotos|Images|Bilder|תמונות|صور|Foto|Fotos|画像|图片|이미지|चित्र|Foto’s|Фото|Obrazy|Resim|Фото
Copy|Copiar|Copier|Kopieren|העתקה|نسخ|Copia|Copiar|コピー|复制|복사|कॉपी|Kopieer|Копия|Kopiuj|Kopyala|Копія
Pin|Fijar|Épingler|Fixieren|הצמדה|تثبيت|Fissa|Fixar|固定|固定|고정|पिन|Vast|Закреп.|Przypnij|Sabitle|Закріп.
Unpin|Soltar|Détacher|Lösen|שחרור|إلغاء|Stacca|Soltar|解除|取消固定|해제|हटाएँ|Los|Откреп.|Odepnij|Kaldır|Відкріп.
Enable history|Activar historial|Activer|Aktivieren|הפעלת היסטוריה|تفعيل السجل|Attiva cronologia|Ativar histórico|履歴を有効化|启用历史记录|기록 켜기|इतिहास चालू|Inschakelen|Включить|Włącz historię|Geçmişi aç|Увімкнути
Turn off history|Desactivar|Désactiver|Deaktivieren|כיבוי היסטוריה|إيقاف السجل|Disattiva|Desativar|履歴を無効化|关闭历史记录|기록 끄기|इतिहास बंद|Uitschakelen|Выключить|Wyłącz historię|Geçmişi kapat|Вимкнути
Open|Abrir|Ouvrir|Öffnen|פתח|فتح|Apri|Abrir|開く|打开|열기|खोलें|Openen|Открыть|Otwórz|Aç|Відкрити
Local agents|Agentes locales|Agents locaux|Lokale Agenten|סוכנים מקומיים|وكلاء محليون|Agenti locali|Agentes locais|ローカルエージェント|本地智能体|로컬 에이전트|स्थानीय एजेंट|Lokale agenten|Локальные агенты|Lokalni agenci|Yerel ajanlar|Локальні агенти
Review|Revisar|Vérifier|Prüfen|בדיקה|مراجعة|Verifica|Revisar|確認|查看|검토|समीक्षा|Bekijken|Проверить|Sprawdź|İncele|Перегляд
Working|Activo|Actif|Aktiv|פעיל|يعمل|Attivo|Ativo|作業中|工作中|작업 중|सक्रिय|Actief|Работает|Pracuje|Çalışıyor|Працює
Waiting|Espera|Attente|Wartet|ממתין|ينتظر|Attesa|Espera|待機中|等待|대기 중|प्रतीक्षा|Wacht|Ожидает|Czeka|Bekliyor|Очікує
Done|Listo|Terminé|Fertig|הושלם|تم|Fatto|Pronto|完了|完成|완료|पूर्ण|Klaar|Готово|Gotowe|Bitti|Готово
Idle|Inactivo|Inactif|Inaktiv|לא פעיל|خامل|Inattivo|Inativo|休止|空闲|유휴|निष्क्रिय|Inactief|Простой|Bezczynny|Boşta|Без дій
Camera|Cámara|Caméra|Kamera|מצלמה|كاميرا|Fotocamera|Câmera|カメラ|相机|카메라|कैमरा|Camera|Камера|Kamera|Kamera|Камера
Volume mixer|Mezclador|Mixeur|Lautstärke|מערבל עוצמה|مازج الصوت|Mixer|Mixer|音量ミキサー|音量合成器|볼륨 믹서|वॉल्यूम मिक्सर|Volumemixer|Микшер|Mikser|Ses düzeyi|Мікшер
Start camera|Iniciar cámara|Activer la caméra|Kamera starten|הפעלת מצלמה|تشغيل الكاميرا|Avvia fotocamera|Iniciar câmera|カメラ開始|启动相机|카메라 켜기|कैमरा चालू|Camera starten|Включить камеру|Włącz kamerę|Kamerayı aç|Увімкнути камеру
Stop camera|Parar cámara|Arrêter la caméra|Kamera stoppen|עצירת מצלמה|إيقاف الكاميرا|Ferma fotocamera|Parar câmera|カメラ停止|关闭相机|카메라 끄기|कैमरा बंद|Camera stoppen|Отключить камеру|Wyłącz kamerę|Kamerayı kapat|Вимкнути камеру
Mute|Silencio|Couper|Stumm|השתק|كتم|Silenzia|Silenciar|消音|静音|음소거|मौन|Dempen|Отключить|Wycisz|Sessiz|Вимкнути
Unmute|Activar|Rétablir|Ton an|בטל השתקה|إلغاء الكتم|Riattiva|Ativar|消音解除|取消静音|음소거 해제|ध्वनि चालू|Hervatten|Включить|Włącz|Ses aç|Увімкнути
Show|Mostrar|Afficher|Zeigen|הצג|إظهار|Mostra|Exibir|表示|显示|표시|दिखाएँ|Tonen|Показать|Pokaż|Göster|Показати
Hide|Ocultar|Masquer|Verbergen|הסתר|إخفاء|Nascondi|Ocultar|非表示|隐藏|숨김|छिपाएँ|Verberg|Скрыть|Ukryj|Gizle|Сховати
Pick color|Elegir color|Pipette|Farbe|בחירת צבע|اختيار لون|Colore|Escolher cor|色を取得|取色|색 선택|रंग चुनें|Kleur|Взять цвет|Kolor|Renk seç|Колір
Off|No|Non|Aus|כבוי|معطل|No|Não|オフ|关|끔|बंद|Uit|Выкл|Wył.|Kapalı|Вимк.
Running|En curso|En cours|Läuft|פעיל|يعمل|In corso|Em curso|実行中|运行中|실행 중|चालू|Actief|Запущен|W toku|Çalışıyor|Працює
Paused|En pausa|En pause|Pausiert|מושהה|متوقف|In pausa|Pausado|一時停止|已暂停|일시 중지|रुका|Gepauzeerd|Пауза|Pauza|Durakladı|Пауза
Ready|Listo|Prêt|Bereit|מוכן|جاهز|Pronto|Pronto|準備完了|就绪|준비|तैयार|Klaar|Готов|Gotowe|Hazır|Готово
Finished|Finalizado|Terminé|Fertig|הסתיים|انتهى|Finito|Concluído|終了|已完成|완료|पूरा|Voltooid|Завершён|Koniec|Bitti|Завершено
Preferences|Preferencias|Préférences|Einstellungen|העדפות|التفضيلات|Preferenze|Preferências|設定|偏好|환경설정|प्राथमिकताएँ|Voorkeuren|Настройки|Preferencje|Tercihler|Параметри
Drag to reorder|Arrastra para ordenar|Glisser pour réorganiser|Zum Sortieren ziehen|גררו לשינוי הסדר|اسحب لإعادة الترتيب|Trascina per riordinare|Arraste para reordenar|ドラッグで並べ替え|拖动排序|드래그하여 정렬|खींचकर क्रम बदलें|Sleep om te ordenen|Перетащите для сортировки|Przeciągnij, by ustawić|Sürükleyerek sırala|Перетягніть для зміни порядку
Agent companions|Mascotas de agentes|Compagnons des agents|Agentenbegleiter|דמויות סוכנים|رفاق الوكلاء|Compagni degli agenti|Mascotes dos agentes|エージェントの仲間|智能体伙伴|에이전트 친구|एजेंट साथी|Agentmaatjes|Спутники агентов|Towarzysze agentów|Ajan arkadaşları|Супутники агентів
Auto lyrics via LRCLIB|Letras automáticas con LRCLIB|Paroles auto via LRCLIB|Liedtexte über LRCLIB|מילים אוטומטיות דרך LRCLIB|كلمات تلقائية عبر LRCLIB|Testi automatici via LRCLIB|Letras automáticas via LRCLIB|LRCLIBで歌詞を自動取得|通过 LRCLIB 自动获取歌词|LRCLIB 자동 가사|LRCLIB से स्वतः बोल|Songteksten via LRCLIB|Автотексты из LRCLIB|Teksty z LRCLIB|LRCLIB otomatik sözleri|Автотексти з LRCLIB
Record split|Marcar vuelta|Tour|Runde|זמן ביניים|تسجيل جولة|Giro|Volta|ラップ|计次|구간 기록|लैप दर्ज करें|Rondetijd|Отсечка|Okrążenie|Tur kaydet|Відсічка
No splits yet|Sin vueltas|Aucun tour|Keine Runden|אין זמני ביניים|لا توجد جولات|Nessun giro|Sem voltas|ラップなし|暂无记录|기록 없음|कोई लैप नहीं|Geen rondes|Нет отсечек|Brak okrążeń|Tur yok|Немає відсічок
Open tasks|Ver tareas|Voir les tâches|Aufgaben öffnen|פתיחת משימות|فتح المهام|Apri attività|Abrir tarefas|タスクを開く|打开任务|작업 열기|कार्य खोलें|Taken openen|Открыть задачи|Otwórz zadania|Görevleri aç|Відкрити завдання
Back to tools|Herramientas|Outils|Werkzeuge|חזרה לכלים|العودة للأدوات|Strumenti|Ferramentas|ツールに戻る|返回工具|도구로 돌아가기|टूल पर लौटें|Naar tools|К инструментам|Narzędzia|Araçlara dön|До інструментів
Camera off|Cámara apagada|Caméra éteinte|Kamera aus|מצלמה כבויה|الكاميرا مغلقة|Fotocamera spenta|Câmera desligada|カメラオフ|摄像头已关闭|카메라 꺼짐|कैमरा बंद|Camera uit|Камера выключена|Kamera wyłączona|Kamera kapalı|Камеру вимкнено
No alarms|Sin alarmas|Aucune alarme|Keine Wecker|אין התראות|لا منبهات|Nessuna sveglia|Sem alarmes|アラームなし|没有闹钟|알람 없음|कोई अलार्म नहीं|Geen wekkers|Нет будильников|Brak alarmów|Alarm yok|Немає будильників
No active agents|Sin agentes activos|Aucun agent actif|Keine aktiven Agenten|אין סוכנים פעילים|لا وكلاء نشطين|Nessun agente attivo|Sem agentes ativos|稼働中のエージェントなし|无活跃智能体|활성 에이전트 없음|कोई सक्रिय एजेंट नहीं|Geen actieve agenten|Нет активных агентов|Brak aktywnych agentów|Etkin ajan yok|Немає активних агентів
Search clipboard|Buscar|Rechercher|Suchen|חיפוש בלוח|بحث في الحافظة|Cerca|Pesquisar|検索|搜索剪贴板|검색|खोजें|Zoeken|Поиск|Szukaj|Ara|Пошук
Clear shelf|Vaciar|Vider|Leeren|ריקון המדף|إفراغ الرف|Svuota|Esvaziar|すべて削除|清空|비우기|खाली करें|Legen|Очистить|Wyczyść|Temizle|Очистити
Copied|Copiado|Copié|Kopiert|הועתק|تم النسخ|Copiato|Copiado|コピー済み|已复制|복사됨|कॉपी हुआ|Gekopieerd|Скопировано|Skopiowano|Kopyalandı|Скопійовано
Unavailable|No disponible|Indisponible|Nicht verfügbar|לא זמין|غير متاح|Non disponibile|Indisponível|利用不可|不可用|사용 불가|अनुपलब्ध|Niet beschikbaar|Недоступно|Niedostępne|Kullanılamıyor|Недоступно
Press keys...|Pulsa teclas...|Appuyez...|Tasten drücken|הקש מקשים|اضغط المفاتيح|Premi i tasti|Pressione as teclas|キーを押す|请按键|키 입력|कुंजी दबाएँ|Druk toetsen|Нажмите клавиши|Naciśnij klawisze|Tuşlara bas|Натисніть клавіші
Collapse OpenIsland|Contraer OpenIsland|Réduire OpenIsland|OpenIsland einklappen|מזעור OpenIsland|طي OpenIsland|Riduci OpenIsland|Recolher OpenIsland|OpenIslandを閉じる|收起 OpenIsland|OpenIsland 접기|OpenIsland समेटें|OpenIsland inklappen|Свернуть OpenIsland|Zwiń OpenIsland|OpenIsland daralt|Згорнути OpenIsland
Start music in another app|Pon música en otra app|Lancez de la musique ailleurs|Musik in anderer App starten|הפעל מוזיקה ביישום אחר|شغل الموسيقى في تطبيق آخر|Avvia musica in un'altra app|Toque música em outro app|別のアプリで音楽を再生|在其他应用中播放音乐|다른 앱에서 음악 재생|दूसरे ऐप में संगीत चलाएँ|Speel muziek in een andere app|Включите музыку в другом приложении|Włącz muzykę w innej aplikacji|Başka uygulamada müzik çal|Увімкніть музику в іншій програмі
Turn on YouTube captions|Activa subtítulos en YouTube|Activez les sous-titres YouTube|YouTube-Untertitel aktivieren|הפעל כתוביות ביוטיוב|شغل ترجمة YouTube|Attiva sottotitoli YouTube|Ative legendas no YouTube|YouTubeの字幕をオン|开启 YouTube 字幕|YouTube 자막 켜기|YouTube कैप्शन चालू करें|Zet YouTube-ondertitels aan|Включите субтитры YouTube|Włącz napisy YouTube|YouTube altyazılarını aç|Увімкніть субтитри YouTube
Waiting for lyrics|Esperando la letra|En attente des paroles|Warte auf Songtext|ממתין למילים|بانتظار الكلمات|In attesa del testo|Aguardando a letra|歌詞を待機中|等待歌词|가사 대기 중|बोल की प्रतीक्षा|Wachten op tekst|Ожидание текста|Oczekiwanie na tekst|Sözler bekleniyor|Очікування тексту
Clipboard history is off|Historial desactivado|Historique désactivé|Verlauf deaktiviert|היסטוריית הלוח כבויה|السجل معطل|Cronologia disattivata|Histórico desativado|履歴はオフです|剪贴板历史已关闭|기록 꺼짐|इतिहास बंद है|Geschiedenis uit|История отключена|Historia wyłączona|Geçmiş kapalı|Журнал вимкнено
No results|Sin resultados|Aucun résultat|Keine Ergebnisse|אין תוצאות|لا نتائج|Nessun risultato|Sem resultados|結果なし|无结果|결과 없음|कोई परिणाम नहीं|Geen resultaten|Нет результатов|Brak wyników|Sonuç yok|Немає результатів
No camera or permission|Sin cámara o permiso|Caméra ou accès indisponible|Keine Kamera oder Berechtigung|אין מצלמה או הרשאה|لا كاميرا أو إذن|Fotocamera o permesso assente|Sem câmera ou permissão|カメラまたは権限がありません|无相机或权限|카메라 또는 권한 없음|कैमरा या अनुमति नहीं|Geen camera of toestemming|Нет камеры или разрешения|Brak kamery lub uprawnień|Kamera veya izin yok|Немає камери або дозволу
Starting camera...|Iniciando cámara...|Démarrage caméra...|Kamera startet...|מפעיל מצלמה...|تشغيل الكاميرا...|Avvio fotocamera...|Iniciando câmera...|カメラを起動中|正在启动相机|카메라 시작 중|कैमरा चालू हो रहा है|Camera starten...|Запуск камеры...|Uruchamianie kamery...|Kamera başlatılıyor...|Запуск камери...
Video only. No recording.|Vídeo sin grabación.|Vidéo sans enregistrement.|Nur Vorschau. Keine Aufnahme.|תצוגה בלבד. ללא הקלטה.|عرض فقط دون تسجيل|Solo anteprima. Nessun video salvato.|Só vídeo. Sem gravação.|プレビューのみ。録画なし|仅预览，不录制|미리보기만, 녹화 안 함|केवल वीडियो। रिकॉर्डिंग नहीं।|Alleen beeld. Geen opname.|Без записи видео.|Podgląd bez nagrywania.|Sadece görüntü. Kayıt yok.|Перегляд без запису.
Alarm set|Alarma programada|Alarme réglée|Wecker gestellt|התראה נקבעה|تم ضبط المنبه|Sveglia impostata|Alarme definido|アラーム設定済み|闹钟已设置|알람 설정됨|अलार्म सेट हुआ|Wekker ingesteld|Будильник установлен|Ustawiono alarm|Alarm kuruldu|Будильник установлено
Alarm finished|Alarma finalizada|Alarme terminée|Wecker abgelaufen|הגיע הזמן|انتهى المنبه|Sveglia terminata|Alarme encerrado|アラーム終了|闹钟响了|알람 종료|अलार्म समाप्त|Wekker afgelopen|Будильник сработал|Koniec alarmu|Alarm bitti|Будильник спрацював
Timer finished|Tiempo agotado|Temps écoulé|Zeit abgelaufen|הזמן נגמר|انتهى الوقت|Tempo scaduto|Tempo esgotado|タイマー終了|计时结束|타이머 종료|समय समाप्त|Tijd om|Время вышло|Czas minął|Süre doldu|Час вийшов
"#;
#[cfg(test)]
mod tests {
    #[test]
    fn complete_rows() {
        let mut seen = std::collections::HashSet::new();
        for line in super::CATALOG.lines().filter(|line| !line.is_empty()) {
            let fields: Vec<_> = line.split('|').collect();
            assert_eq!(fields.len(), super::NAMES.len(), "{}", fields[0]);
            assert!(
                seen.insert(fields[0]) && fields.iter().all(|word| !word.trim().is_empty()),
                "{}",
                fields[0]
            );
        }
    }
}
