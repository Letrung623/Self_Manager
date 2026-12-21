package app.selfmanager.android

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.view.View
import android.widget.RemoteViews
import org.json.JSONObject
import java.util.Calendar

private class BoardStyle(val name: String, val ink: Int, val tile: Int)

private val STYLES = listOf(
  BoardStyle("Deadline", 0xFFEF4638.toInt(), R.drawable.widget_tile_deadline),
  BoardStyle("Quan trọng", 0xFFB86F00.toInt(), R.drawable.widget_tile_important),
  BoardStyle("Không quan trọng lắm", 0xFF3D7FF2.toInt(), R.drawable.widget_tile_minor),
  BoardStyle("Nhờ người", 0xFF6C747B.toInt(), R.drawable.widget_tile_delegated),
)
private const val DOT_OFF = 0xFFD5D9DC.toInt()
private val WEEKDAYS = listOf("Chủ Nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy")

/** Parsed `WidgetSnapshot` from crates/app/src/phone.rs. */
internal class Snapshot(json: JSONObject) {
  val date: String = json.optString("date")
  val sessions: Int = json.optInt("sessions_today")
  val syncAt: Long? = if (json.isNull("sync_at_ms")) null else json.optLong("sync_at_ms")
  val boards: List<Pair<Int, List<String>>> = (0 until 4).map { i ->
    val b = json.optJSONArray("boards")?.optJSONObject(i)
    val titles = b?.optJSONArray("titles")
    (b?.optInt("count") ?: 0) to (0 until (titles?.length() ?: 0)).map { titles!!.optString(it) }
  }

  fun dateLabel(): String {
    val p = date.split("-").mapNotNull { it.toIntOrNull() }
    if (p.size != 3) return ""
    val c = Calendar.getInstance().apply { set(p[0], p[1] - 1, p[2]) }
    return "%s, %02d/%02d".format(WEEKDAYS[c.get(Calendar.DAY_OF_WEEK) - 1], p[2], p[1])
  }

  fun syncLabel(prefix: String): String {
    val at = syncAt ?: return "Chưa đồng bộ"
    val c = Calendar.getInstance().apply { timeInMillis = at }
    return "%s%02d:%02d".format(prefix, c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE))
  }
}

abstract class MatrixWidget : AppWidgetProvider() {
  abstract fun render(context: Context, id: Int): RemoteViews

  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
    for (id in ids) manager.updateAppWidget(id, render(context, id))
  }

  companion object {
    private const val PREFS = "matrix_widget"
    private const val SNAPSHOT = "snapshot"

    internal fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun save(context: Context, json: String) {
      prefs(context).edit().putString(SNAPSHOT, json).apply()
      val manager = AppWidgetManager.getInstance(context)
      for (provider in listOf(MatrixWidgetLarge(), MatrixWidgetSmall())) {
        val ids = manager.getAppWidgetIds(ComponentName(context, provider.javaClass))
        provider.onUpdate(context, manager, ids)
      }
    }

    private fun load(context: Context): Snapshot? =
      prefs(context).getString(SNAPSHOT, null)?.let { runCatching { Snapshot(JSONObject(it)) }.getOrNull() }

    internal fun openApp(context: Context): PendingIntent =
      PendingIntent.getActivity(
        context, 0,
        Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
      )

    internal fun fillTitles(views: RemoteViews, lines: IntArray, more: Int, count: Int, titles: List<String>) {
      lines.forEachIndexed { j, id ->
        val text = titles.getOrNull(j)?.let { "○ $it" } ?: if (j == 0 && count == 0) "Không có việc" else ""
        views.setTextViewText(id, text)
        views.setViewVisibility(id, if (text.isEmpty()) View.GONE else View.VISIBLE)
      }
      val hidden = count - titles.size
      views.setTextViewText(more, if (hidden > 0) "+$hidden việc" else "")
      views.setViewVisibility(more, if (hidden > 0) View.VISIBLE else View.GONE)
    }

    internal fun fillFooter(views: RemoteViews, snap: Snapshot?, short: Boolean) {
      if (snap == null) {
        views.setTextViewText(R.id.sessions, "Mở app để cập nhật")
        views.setTextViewText(R.id.synced, "")
        return
      }
      views.setTextViewText(R.id.sessions, if (short) "⏱ ${snap.sessions}/4" else "⏱ ${snap.sessions}/4 phiên")
      views.setTextViewText(R.id.synced, snap.syncLabel(if (short) "↻ " else "Đồng bộ "))
    }

    internal fun snapshot(context: Context) = load(context)
  }
}

class MatrixWidgetLarge : MatrixWidget() {
  private val tiles = intArrayOf(R.id.tile0, R.id.tile1, R.id.tile2, R.id.tile3)
  private val names = intArrayOf(R.id.name0, R.id.name1, R.id.name2, R.id.name3)
  private val counts = intArrayOf(R.id.count0, R.id.count1, R.id.count2, R.id.count3)
  private val lines = arrayOf(
    intArrayOf(R.id.b0_0, R.id.b0_1, R.id.b0_2),
    intArrayOf(R.id.b1_0, R.id.b1_1, R.id.b1_2),
    intArrayOf(R.id.b2_0, R.id.b2_1, R.id.b2_2),
    intArrayOf(R.id.b3_0, R.id.b3_1, R.id.b3_2),
  )
  private val more = intArrayOf(R.id.b0_more, R.id.b1_more, R.id.b2_more, R.id.b3_more)

  override fun render(context: Context, id: Int): RemoteViews {
    val snap = snapshot(context)
    val views = RemoteViews(context.packageName, R.layout.widget_matrix_large)
    views.setTextViewText(R.id.date, snap?.dateLabel() ?: "")
    STYLES.forEachIndexed { i, style ->
      val (count, titles) = snap?.boards?.get(i) ?: (0 to emptyList())
      views.setTextViewText(names[i], style.name)
      views.setTextColor(names[i], style.ink)
      views.setTextViewText(counts[i], count.toString())
      views.setTextColor(counts[i], style.ink)
      fillTitles(views, lines[i], more[i], count, titles)
      views.setOnClickPendingIntent(tiles[i], openApp(context))
    }
    views.setOnClickPendingIntent(R.id.root, openApp(context))
    fillFooter(views, snap, short = false)
    return views
  }
}

class MatrixWidgetSmall : MatrixWidget() {
  private val dots = intArrayOf(R.id.dot0, R.id.dot1, R.id.dot2, R.id.dot3)

  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action != ACTION_CYCLE) {
      super.onReceive(context, intent)
      return
    }
    val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
    if (id == AppWidgetManager.INVALID_APPWIDGET_ID) return
    val step = intent.getIntExtra(EXTRA_STEP, 1)
    prefs(context).edit().putInt(key(id), Math.floorMod(board(context, id) + step, STYLES.size)).apply()
    AppWidgetManager.getInstance(context).updateAppWidget(id, render(context, id))
  }

  override fun onDeleted(context: Context, ids: IntArray) {
    prefs(context).edit().apply { ids.forEach { remove(key(it)) } }.apply()
  }

  private fun key(id: Int) = "board_$id"

  private fun board(context: Context, id: Int) = prefs(context).getInt(key(id), 0)

  private fun cycle(context: Context, id: Int, step: Int): PendingIntent {
    val intent = Intent(context, MatrixWidgetSmall::class.java)
      .setAction(ACTION_CYCLE)
      .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
      .putExtra(EXTRA_STEP, step)
    val code = id * 2 + if (step > 0) 1 else 0
    return PendingIntent.getBroadcast(context, code, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  override fun render(context: Context, id: Int): RemoteViews {
    val snap = snapshot(context)
    val i = board(context, id)
    val style = STYLES[i]
    val (count, titles) = snap?.boards?.get(i) ?: (0 to emptyList())
    val views = RemoteViews(context.packageName, R.layout.widget_matrix_small)
    views.setTextViewText(R.id.label, "${style.name} · $count")
    views.setTextColor(R.id.label, style.ink)
    views.setInt(R.id.board, "setBackgroundResource", style.tile)
    fillTitles(views, intArrayOf(R.id.s_0, R.id.s_1, R.id.s_2), R.id.s_more, count, titles)
    dots.forEachIndexed { j, dot -> views.setTextColor(dot, if (j == i) style.ink else DOT_OFF) }
    views.setOnClickPendingIntent(R.id.prev, cycle(context, id, -1))
    views.setOnClickPendingIntent(R.id.next, cycle(context, id, 1))
    views.setOnClickPendingIntent(R.id.board, openApp(context))
    fillFooter(views, snap, short = true)
    return views
  }

  companion object {
    private const val ACTION_CYCLE = "app.selfmanager.android.WIDGET_CYCLE"
    private const val EXTRA_STEP = "step"
  }
}
