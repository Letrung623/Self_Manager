package app.selfmanager.android

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.view.Gravity
import android.view.View
import android.widget.RemoteViews
import android.widget.RemoteViewsService
import org.json.JSONArray
import org.json.JSONObject

private const val UNTITLED = "Chưa có tên"

internal object NoteTarget {
  private const val EXTRA_NOTE = "note_id"
  private const val EXTRA_NEW = "note_new"
  private var waiting: Intent? = null

  fun intent(context: Context): Intent =
    Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

  fun open(id: String): Intent = Intent().putExtra(EXTRA_NOTE, id)

  fun openIntent(context: Context, id: String): Intent = intent(context).putExtra(EXTRA_NOTE, id)

  fun newIntent(context: Context): Intent = intent(context).putExtra(EXTRA_NEW, true)

  @Synchronized
  fun keep(intent: Intent?) {
    if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
    if (intent.hasExtra(EXTRA_NOTE) || intent.hasExtra(EXTRA_NEW)) waiting = intent
  }

  @Synchronized
  fun take(): JSONObject? {
    val intent = waiting ?: return null
    waiting = null
    return JSONObject().put("id", intent.getStringExtra(EXTRA_NOTE) ?: JSONObject.NULL)
  }
}

internal object NoteStore {
  private const val PREFS = "note_widgets"
  private const val LIST = "list"
  private const val GONE = "gone"

  private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

  private fun key(widget: Int) = "note_$widget"

  fun list(context: Context): JSONArray? =
    prefs(context).getString(LIST, null)?.let { runCatching { JSONArray(it) }.getOrNull() }

  fun note(context: Context, widget: Int): JSONObject? =
    prefs(context).getString(key(widget), null)?.let { runCatching { JSONObject(it) }.getOrNull() }

  fun isGone(note: JSONObject) = note.optBoolean(GONE)

  fun bind(context: Context, widget: Int, note: String) {
    prefs(context).edit().putString(key(widget), note).apply()
  }

  fun forget(context: Context, widgets: IntArray) {
    prefs(context).edit().apply { widgets.forEach { remove(key(it)) } }.apply()
  }

  fun pinned(context: Context): List<String> =
    NoteWidget.ids(context).toList().mapNotNull { note(context, it)?.optString("id") }.distinct()

  fun save(context: Context, args: JSONObject) {
    val notes = args.getJSONArray("notes").let { all -> (0 until all.length()).map { all.getJSONObject(it) } }
    val gone = args.getJSONArray("gone").let { all -> (0 until all.length()).map { all.getString(it) } }
    prefs(context).edit().apply {
      putString(LIST, args.getJSONArray("list").toString())
      for (widget in NoteWidget.ids(context)) {
        val id = note(context, widget)?.optString("id") ?: continue
        val now = notes.firstOrNull { it.getString("id") == id }
          ?: if (id in gone) JSONObject().put("id", id).put(GONE, true) else continue
        putString(key(widget), now.toString())
      }
    }.apply()
  }
}

/** The colours come with the note (`notes/looks.rs`); only the pictures live here. */
private class NoteLook(json: JSONObject) {
  val paper = Color.parseColor(json.getString("paper"))
  val ink = Color.parseColor(json.getString("ink"))
  val muted = Color.parseColor(json.getString("muted"))
  val line = Color.parseColor(json.getString("line"))
  val picture = when (json.getString("id")) {
    "sticky" -> R.drawable.widget_note_sticky
    "grid" -> R.drawable.widget_note_grid
    "night" -> R.drawable.widget_note_night
    "blossom" -> R.drawable.widget_note_blossom
    "sea" -> R.drawable.widget_note_sea
    else -> null
  }

  companion object {
    fun of(note: JSONObject?): NoteLook? = note?.optJSONObject("look")?.let { NoteLook(it) }
  }
}

private fun RemoteViews.tint(view: Int, color: Int) = setInt(view, "setColorFilter", color)

private fun RemoteViews.show(view: Int, shown: Boolean) = setViewVisibility(view, if (shown) View.VISIBLE else View.GONE)

private fun RemoteViews.dress(context: Context, look: NoteLook?) {
  setInt(R.id.root, "setBackgroundResource", if (look == null) R.drawable.widget_bg else 0)
  show(R.id.sheet, look != null)
  show(R.id.edge, look != null)
  show(R.id.picture, look?.picture != null)
  look?.let {
    tint(R.id.paper, it.paper)
    tint(R.id.edge, it.line)
    it.picture?.let { picture -> setImageViewResource(R.id.picture, picture) }
  }
  setTextColor(R.id.title, look?.ink ?: context.getColor(R.color.widget_ink))
  setTextColor(R.id.empty, look?.muted ?: context.getColor(R.color.widget_muted))
}

private fun mutable() =
  if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE
  else PendingIntent.FLAG_UPDATE_CURRENT

private val ROWS_TRAVEL_WITH_VIEWS = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S

private fun putRows(context: Context, views: RemoteViews, widget: Int, kind: String) {
  if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
    val rows = rowsOf(context, widget, kind).apply { onDataSetChanged() }
    val items = RemoteViews.RemoteCollectionItems.Builder().setViewTypeCount(1)
    for (i in 0 until rows.count) rows.getViewAt(i)?.let { items.addItem(i.toLong(), it) }
    views.setRemoteAdapter(R.id.rows, items.build())
    return
  }
  val service = Intent(context, NoteRowsService::class.java)
    .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widget)
    .putExtra(NoteRowsService.EXTRA_KIND, kind)
    .setData(Uri.parse("selfmanager://$kind/$widget"))
  views.setRemoteAdapter(R.id.rows, service)
}

private fun rowsOf(context: Context, widget: Int, kind: String): Rows =
  if (kind == NoteRowsService.KIND_LIST) ListRows(context) else NoteLines(context, widget)

private fun activity(context: Context, code: Int, intent: Intent, flags: Int): PendingIntent =
  PendingIntent.getActivity(context, code, intent, flags)

private const val FIXED = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
private const val CODE_ROW = 1
private const val CODE_NEW = 2
private const val CODE_NOTE = 1000

class NoteListWidget : AppWidgetProvider() {
  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
    val list = NoteStore.list(context)
    for (id in ids) {
      val views = RemoteViews(context.packageName, R.layout.widget_note_list)
      putRows(context, views, id, NoteRowsService.KIND_LIST)
      views.setEmptyView(R.id.rows, R.id.empty)
      views.setTextViewText(R.id.empty, if (list == null) "Mở app để cập nhật" else "Chưa có ghi chú nào")
      views.setPendingIntentTemplate(R.id.rows, activity(context, CODE_ROW, NoteTarget.intent(context), mutable()))
      views.setOnClickPendingIntent(R.id.add, activity(context, CODE_NEW, NoteTarget.newIntent(context), FIXED))
      views.setOnClickPendingIntent(R.id.root, MatrixWidget.openApp(context))
      manager.updateAppWidget(id, views)
    }
    if (!ROWS_TRAVEL_WITH_VIEWS) manager.notifyAppWidgetViewDataChanged(ids, R.id.rows)
  }

  companion object {
    fun redraw(context: Context) {
      val manager = AppWidgetManager.getInstance(context)
      val ids = manager.getAppWidgetIds(ComponentName(context, NoteListWidget::class.java))
      if (ids.isNotEmpty()) NoteListWidget().onUpdate(context, manager, ids)
    }
  }
}

class NoteWidget : AppWidgetProvider() {
  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action != ACTION_PINNED) {
      super.onReceive(context, intent)
      return
    }
    val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
    val note = intent.getStringExtra(EXTRA_CONTENT)
    if (id == AppWidgetManager.INVALID_APPWIDGET_ID || note == null) return
    NoteStore.bind(context, id, note)
    onUpdate(context, AppWidgetManager.getInstance(context), intArrayOf(id))
  }

  override fun onDeleted(context: Context, ids: IntArray) {
    NoteStore.forget(context, ids)
  }

  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
    for (id in ids) {
      val note = NoteStore.note(context, id)
      val gone = note != null && NoteStore.isGone(note)
      val views = RemoteViews(context.packageName, R.layout.widget_note)
      views.dress(context, NoteLook.of(note))
      views.setTextViewText(R.id.title, if (gone) "Ghi chú" else note?.optString("title")?.ifEmpty { UNTITLED } ?: "Ghi chú")
      putRows(context, views, id, NoteRowsService.KIND_NOTE)
      views.setEmptyView(R.id.rows, R.id.empty)
      views.setTextViewText(
        R.id.empty,
        if (note == null) "Chưa chọn ghi chú" else if (gone) "Ghi chú này đã được xóa" else "",
      )
      val open = if (note == null || gone) NoteTarget.intent(context) else NoteTarget.openIntent(context, note.getString("id"))
      views.setPendingIntentTemplate(R.id.rows, activity(context, CODE_ROW, NoteTarget.intent(context), mutable()))
      views.setOnClickPendingIntent(R.id.root, activity(context, CODE_NOTE + id, open, FIXED))
      manager.updateAppWidget(id, views)
    }
    if (!ROWS_TRAVEL_WITH_VIEWS) manager.notifyAppWidgetViewDataChanged(ids, R.id.rows)
  }

  companion object {
    private const val ACTION_PINNED = "app.selfmanager.android.NOTE_PINNED"
    private const val EXTRA_CONTENT = "note"
    private const val PREVIEW_LINES = 12

    fun ids(context: Context): IntArray =
      AppWidgetManager.getInstance(context).getAppWidgetIds(ComponentName(context, NoteWidget::class.java))

    fun redraw(context: Context) {
      val ids = ids(context)
      if (ids.isNotEmpty()) NoteWidget().onUpdate(context, AppWidgetManager.getInstance(context), ids)
    }

    private fun preview(context: Context, note: JSONObject): RemoteViews {
      val lines = note.getJSONArray("lines")
      val text = (0 until minOf(lines.length(), PREVIEW_LINES)).joinToString("\n") { lines.getJSONObject(it).getString("text") }
      val look = NoteLook.of(note)
      return RemoteViews(context.packageName, R.layout.widget_note).apply {
        dress(context, look)
        setTextViewText(R.id.title, note.getString("title").ifEmpty { UNTITLED })
        setViewVisibility(R.id.rows, View.GONE)
        setTextViewText(R.id.empty, text)
        setTextColor(R.id.empty, look?.ink ?: context.getColor(R.color.widget_ink))
        setInt(R.id.empty, "setGravity", Gravity.TOP or Gravity.START)
      }
    }

    fun pin(context: Context, note: JSONObject): Boolean {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
      val manager = AppWidgetManager.getInstance(context)
      if (!manager.isRequestPinAppWidgetSupported) return false
      val done = Intent(context, NoteWidget::class.java).setAction(ACTION_PINNED).putExtra(EXTRA_CONTENT, note.toString())
      val extras = Bundle().apply { putParcelable(AppWidgetManager.EXTRA_APPWIDGET_PREVIEW, preview(context, note)) }
      val callback = PendingIntent.getBroadcast(context, note.getString("id").hashCode(), done, mutable())
      return manager.requestPinAppWidget(ComponentName(context, NoteWidget::class.java), extras, callback)
    }
  }
}

class NoteRowsService : RemoteViewsService() {
  override fun onGetViewFactory(intent: Intent): RemoteViewsFactory {
    val widget = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
    return rowsOf(applicationContext, widget, intent.getStringExtra(EXTRA_KIND) ?: KIND_NOTE)
  }

  companion object {
    const val EXTRA_KIND = "kind"
    const val KIND_LIST = "list"
    const val KIND_NOTE = "note"
  }
}

private abstract class Rows(protected val context: Context) : RemoteViewsService.RemoteViewsFactory {
  protected var items: List<JSONObject> = emptyList()

  protected abstract fun load(): JSONArray?

  protected abstract fun draw(item: JSONObject): RemoteViews

  override fun onCreate() {}

  override fun onDestroy() {}

  override fun onDataSetChanged() {
    val all = load()
    items = (0 until (all?.length() ?: 0)).map { all!!.getJSONObject(it) }
  }

  override fun getCount() = items.size

  override fun getViewAt(position: Int): RemoteViews? = items.getOrNull(position)?.let { draw(it) }

  override fun getLoadingView(): RemoteViews? = null

  override fun getViewTypeCount() = 1

  override fun getItemId(position: Int) = position.toLong()

  override fun hasStableIds() = false
}

private class ListRows(context: Context) : Rows(context) {
  override fun load() = NoteStore.list(context)

  override fun draw(item: JSONObject): RemoteViews {
    val views = RemoteViews(context.packageName, R.layout.widget_note_row)
    val snippet = item.optString("snippet")
    views.setTextViewText(R.id.name, item.optString("title").ifEmpty { UNTITLED })
    views.setTextViewText(R.id.snippet, snippet)
    views.setViewVisibility(R.id.snippet, if (snippet.isEmpty()) View.GONE else View.VISIBLE)
    val look = NoteLook.of(item)
    views.show(R.id.color, look != null)
    look?.let {
      views.tint(R.id.dot, it.paper)
      views.tint(R.id.ring, it.line)
    }
    views.setOnClickFillInIntent(R.id.row, NoteTarget.open(item.getString("id")))
    return views
  }
}

private class NoteLines(context: Context, private val widget: Int) : Rows(context) {
  private var id = ""
  private var look: NoteLook? = null

  override fun load(): JSONArray? {
    val note = NoteStore.note(context, widget)
    id = note?.optString("id") ?: ""
    look = NoteLook.of(note)
    return note?.optJSONArray("lines")
  }

  override fun draw(item: JSONObject): RemoteViews {
    val views = RemoteViews(context.packageName, R.layout.widget_note_line)
    val text = SpannableString(item.optString("text"))
    fun style(span: Any) = text.setSpan(span, 0, text.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    when (item.optString("kind")) {
      "heading" -> style(StyleSpan(Typeface.BOLD))
      "done" -> {
        style(StrikethroughSpan())
        style(ForegroundColorSpan(look?.muted ?: context.getColor(R.color.widget_muted)))
      }
    }
    views.setTextViewText(R.id.line, text)
    views.setTextColor(R.id.line, look?.ink ?: context.getColor(R.color.widget_ink))
    views.setOnClickFillInIntent(R.id.line, NoteTarget.open(id))
    return views
  }
}
