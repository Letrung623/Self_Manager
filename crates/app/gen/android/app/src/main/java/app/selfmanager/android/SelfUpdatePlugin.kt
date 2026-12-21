package app.selfmanager.android

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.WebView
import androidx.activity.result.ActivityResult
import androidx.core.content.ContextCompat
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class InstallArgs {
  lateinit var path: String
}

/**
 * Installs an update APK that the Rust side has already downloaded and checked. Android itself
 * refuses the APK unless it is signed with this app's key.
 */
@TauriPlugin
class SelfUpdatePlugin(private val activity: Activity) : Plugin(activity) {
  private val action = "${activity.packageName}.SELF_UPDATE_STATUS"

  private val receiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
      if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
        // Android wants the owner to confirm: show its own install screen.
        @Suppress("DEPRECATION")
        val confirm = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
        confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        activity.startActivity(confirm)
      }
    }
  }

  override fun load(webView: WebView) {
    ContextCompat.registerReceiver(activity, receiver, IntentFilter(action), ContextCompat.RECEIVER_NOT_EXPORTED)
  }

  private fun canInstallNow(): Boolean =
    Build.VERSION.SDK_INT < Build.VERSION_CODES.O || activity.packageManager.canRequestPackageInstalls()

  @Command
  fun canInstall(invoke: Invoke) {
    invoke.resolve(JSObject().put("granted", canInstallNow()))
  }

  /** Opens Android's "Install unknown apps" switch for this app and reports the answer. */
  @Command
  fun requestInstallPermission(invoke: Invoke) {
    if (canInstallNow()) {
      invoke.resolve(JSObject().put("granted", true))
      return
    }
    val intent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${activity.packageName}"))
    startActivityForResult(invoke, intent, "afterInstallSettings")
  }

  @ActivityCallback
  private fun afterInstallSettings(invoke: Invoke, result: ActivityResult) {
    invoke.resolve(JSObject().put("granted", canInstallNow()))
  }

  /** Wi-Fi or another network the owner does not pay for by the megabyte. */
  @Command
  fun unmetered(invoke: Invoke) {
    val cm = activity.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    val caps = cm.getNetworkCapabilities(cm.activeNetwork)
    val ok = caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) == true
    invoke.resolve(JSObject().put("unmetered", ok))
  }

  @Command
  fun install(invoke: Invoke) {
    val args = invoke.parseArgs(InstallArgs::class.java)
    val file = File(args.path)
    val cacheDir = activity.cacheDir.canonicalPath
    if (!file.canonicalPath.startsWith(cacheDir) || !file.isFile) {
      invoke.reject("update file must be in the app cache")
      return
    }
    try {
      val installer = activity.packageManager.packageInstaller
      val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
      params.setAppPackageName(activity.packageName)
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        // Allowed once this app installed itself before; otherwise Android asks anyway.
        params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
      }
      val id = installer.createSession(params)
      installer.openSession(id).use { session ->
        session.openWrite("base.apk", 0, file.length()).use { out ->
          file.inputStream().use { it.copyTo(out) }
          session.fsync(out)
        }
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or
          (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0)
        val pending = PendingIntent.getBroadcast(activity, id, Intent(action).setPackage(activity.packageName), flags)
        session.commit(pending.intentSender)
      }
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: "install failed")
    }
  }
}
