package pt.davidpires.dsot

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import pt.davidpires.dsot.ui.DsotAppScaffold
import pt.davidpires.dsot.ui.theme.DsotTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val appearance by services.appearance.appearance.collectAsStateWithLifecycle()
            DsotTheme(appearance) { DsotAppScaffold(services) }
        }
    }
}
