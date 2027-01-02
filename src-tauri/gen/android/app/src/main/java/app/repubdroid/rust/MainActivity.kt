package app.repubdroid.rust

import android.graphics.Bitmap
import android.os.Build
import android.os.Bundle
import android.view.View
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)

    // Ajuste de barras del sistema, cutout horizontal y teclado virtual (Android 15/16 edge-to-edge, tauri#10631).
    val rootView: View = findViewById(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(rootView) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
      )
      val imeVisible = insets.isVisible(WindowInsetsCompat.Type.ime())
      val imeBottom = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      val bottomPad = if (imeVisible) imeBottom else bars.bottom
      view.setPadding(bars.left, bars.top, bars.right, bottomPad)
      insets
    }
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    // Endurecimiento del WebView: bloquear red externa, acceso a archivos/content y popups.
    with(webView.settings) {
      blockNetworkLoads = true
      allowFileAccess = false
      allowContentAccess = false
      javaScriptCanOpenWindowsAutomatically = false
      setGeolocationEnabled(false)
      setSupportMultipleWindows(false)
    }

    // Proteger contra muerte del proceso renderizador de WebView (wry#1901):
    // evita que Android cierre la app completa y permite recuperar desde journal.jsonl.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val baseClient = webView.webViewClient
      webView.webViewClient = object : WebViewClient() {
        override fun shouldInterceptRequest(
          view: WebView,
          request: WebResourceRequest,
        ): WebResourceResponse? = baseClient.shouldInterceptRequest(view, request)

        override fun shouldOverrideUrlLoading(
          view: WebView,
          request: WebResourceRequest,
        ): Boolean = baseClient.shouldOverrideUrlLoading(view, request)

        override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
          baseClient.onPageStarted(view, url, favicon)
        }

        override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
          baseClient.doUpdateVisitedHistory(view, url, isReload)
        }

        override fun onPageFinished(view: WebView, url: String) {
          baseClient.onPageFinished(view, url)
        }

        override fun onReceivedError(
          view: WebView,
          request: WebResourceRequest,
          error: WebResourceError,
        ) {
          baseClient.onReceivedError(view, request, error)
        }

        override fun onRenderProcessGone(
          view: WebView,
          detail: RenderProcessGoneDetail,
        ): Boolean {
          runOnUiThread {
            runCatching {
              (view.parent as? android.view.ViewGroup)?.removeView(view)
              view.destroy()
            }
            recreate()
          }
          return true
        }
      }
    }
  }
}
