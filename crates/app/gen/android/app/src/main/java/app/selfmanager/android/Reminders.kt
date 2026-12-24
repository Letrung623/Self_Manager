package app.selfmanager.android

import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONArray
import org.json.JSONObject

/**
 * Rings the reminders the Rust core planned, also with the app closed and after a restart of the
 * phone. The notification plugin is not used here: what it schedules from Rust is not stored, so
 * it can neither be listed again nor survive a restart.
 */
object Reminders {
  private const val STORE = "reminders"
  private const val PLAN = "plan"

  /** Forgets the plan given before and arms this one. Reminders already on screen stay. */
  fun replace(context: Context, plan: JSONArray) {
    val alarms = context.getSystemService(AlarmManager::class.java)
    for (r in saved(context)) alarms.cancel(alarmIntent(context, r))
    context.getSharedPreferences(STORE, Context.MODE_PRIVATE).edit().putString(PLAN, plan.toString()).commit()
    for (r in saved(context)) arm(context, alarms, r)
  }

  /** Android drops all alarms when it restarts. Marks that passed meanwhile are left out: their text is no longer true. */
  fun restore(context: Context) {
    val alarms = context.getSystemService(AlarmManager::class.java)
    val now = System.currentTimeMillis()
    for (r in saved(context)) if (r.getLong("at_ms") > now) arm(context, alarms, r)
  }

  private fun saved(context: Context): List<JSONObject> {
    val plan = JSONArray(context.getSharedPreferences(STORE, Context.MODE_PRIVATE).getString(PLAN, null) ?: "[]")
    return List(plan.length()) { plan.getJSONObject(it) }
  }

  /** The key is part of the intent's address, which is what tells one alarm from another. */
  private fun alarmIntent(context: Context, r: JSONObject): PendingIntent {
    val key = r.getString("key")
    val intent = Intent(context, ReminderReceiver::class.java)
      .setData(Uri.fromParts("reminder", key, null))
      .putExtra("key", key)
      .putExtra("title", r.getString("title"))
      .putExtra("body", r.getString("body"))
    return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
  }

  private fun arm(context: Context, alarms: AlarmManager, r: JSONObject) {
    val at = r.getLong("at_ms")
    val intent = alarmIntent(context, r)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !alarms.canScheduleExactAlarms()) {
      alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, intent)
    } else {
      alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, intent)
    }
  }
}

class ReminderReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    when (intent.action) {
      Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> Reminders.restore(context)
      null -> show(context, intent)
    }
  }

  // Without the permission the system drops the notification, which is what the owner chose.
  @SuppressLint("MissingPermission")
  private fun show(context: Context, intent: Intent) {
    val key = intent.getStringExtra("key") ?: return
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      context.getSystemService(NotificationManager::class.java).createNotificationChannel(
        NotificationChannel(CHANNEL, "Nhắc nhở", NotificationManager.IMPORTANCE_HIGH),
      )
    }
    val open = PendingIntent.getActivity(
      context, 0,
      Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
      PendingIntent.FLAG_IMMUTABLE,
    )
    val notification = NotificationCompat.Builder(context, CHANNEL)
      .setSmallIcon(R.drawable.ic_launcher_foreground)
      .setContentTitle(intent.getStringExtra("title"))
      .setContentText(intent.getStringExtra("body"))
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setDefaults(NotificationCompat.DEFAULT_ALL)
      .setOnlyAlertOnce(true)
      .setAutoCancel(true)
      .setContentIntent(open)
      .build()
    // The key as the tag keeps these apart from each other and from the Pomodoro bell's numbers.
    NotificationManagerCompat.from(context).notify(key, 0, notification)
  }

  companion object {
    private const val CHANNEL = "reminders"
  }
}
