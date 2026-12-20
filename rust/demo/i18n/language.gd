extends RefCounted
## English source strings double as fallback keys. Preloading scripts keeps
## the source ZIP playable on first launch without an editor import pass.
const LABELS := {
	"en": "English", "ru": "Русский", "fr": "Français",
	"de": "Deutsch", "ja": "日本語", "zh_CN": "简体中文",
}
const MESSAGES := {
	"en": {},
	"ru": preload("ru.gd").TEXT,
	"fr": preload("fr.gd").TEXT,
	"de": preload("de.gd").TEXT,
	"ja": preload("ja.gd").TEXT,
	"zh_CN": preload("zh_CN.gd").TEXT,
}

var code := "en"
var _path := ""


func load_preference(path: String) -> void:
	_path = path
	code = "en"
	var config := ConfigFile.new()
	if FileAccess.file_exists(path) and config.load(path) == OK:
		var saved: Variant = config.get_value("interface", "language", "en")
		if saved is String and MESSAGES.has(saved):
			code = saved


func select(next: String) -> void:
	if not MESSAGES.has(next):
		return
	code = next
	if _path.is_empty():
		return
	var config := ConfigFile.new()
	config.set_value("interface", "language", code)
	if config.save(_path) != OK:
		push_warning("Could not save the demo language preference")


func text(source: String) -> String:
	return MESSAGES[code].get(source, source)
