package io.github.andresfelipe077.droidsweep

import io.github.andresfelipe077.droidsweep.core.Agent
import io.github.andresfelipe077.droidsweep.core.AgentException
import io.github.andresfelipe077.droidsweep.core.AppData
import io.github.andresfelipe077.droidsweep.core.AppUsage
import io.github.andresfelipe077.droidsweep.core.BatteryReport
import io.github.andresfelipe077.droidsweep.core.BloatApp
import io.github.andresfelipe077.droidsweep.core.BloatCategory
import io.github.andresfelipe077.droidsweep.core.DeviceInfo
import io.github.andresfelipe077.droidsweep.core.DnsStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class AgentResponseTest {

    @Test
    fun returnsDataAsText() {
        assertEquals("0.5", Agent.parseResponse("""{"ok":true,"data":"0.5"}"""))
        assertEquals("1234", Agent.parseResponse("""{"ok":true,"data":1234}""" + "\n"))
        assertEquals("null", Agent.parseResponse("""{"ok":true,"data":null}"""))
    }

    @Test
    fun throwsAgentErrors() {
        val e = assertThrows(AgentException::class.java) {
            Agent.parseResponse("""{"ok":false,"error":"el teléfono denegó la operación"}""")
        }
        assertEquals("el teléfono denegó la operación", e.message)
    }

    @Test
    fun decodesDeviceInfoAndBloat() {
        val info = DeviceInfo.fromJson(
            Agent.parseResponse(
                """{"ok":true,"data":{"manufacturer":"Xiaomi","model":"Redmi 14C","android":"16",""" +
                    """"vendorOs":"OS3.0","storageTotalKb":100,"storageUsedKb":40,"storageFreeKb":60,""" +
                    """"memTotalKb":10,"memAvailableKb":5,"batteryPercent":null,"packages":2,"userPackages":1}}""",
            ),
        )
        assertEquals("Redmi 14C", info.model)
        assertEquals(null, info.batteryPercent)
        assertEquals(0.4f, info.storageUsedFraction, 0.001f)

        val bloat = BloatApp.listFromJson(
            Agent.parseResponse("""{"ok":true,"data":[{"package":"a.b","description":"X","category":"third_party"}]}"""),
        )
        assertEquals(BloatCategory.THIRD_PARTY, bloat.single().category)
    }

    @Test
    fun decodesBatteryReportAndApps() {
        val report = BatteryReport.fromJson(
            """{"level":82,"temperatureC":30,"health":"buena","voltageMv":4184,"charging":true,""" +
                """"capacityMah":5160,"drainMah":1014,"timeOnBattery":"7h 12m",""" +
                """"apps":[{"package":"com.whatsapp","totalMah":63.8,"foregroundMah":11.7,"backgroundMah":28.84}]}""",
        )
        assertEquals(30.0, report.temperatureC!!, 0.001)
        assertEquals(28.84, report.apps.single().backgroundMah, 0.001)

        val apps = AppUsage.listFromJson(
            """[{"package":"com.a","daysSinceUse":null,"bucket":"rare","restricted":true,"frozen":false,""" +
                """"protected":false,"totalMah":1.5,"backgroundMah":0.5}]""",
        )
        assertEquals(null, apps.single().daysSinceUse)
        assertEquals(true, apps.single().restricted)
    }

    @Test
    fun `parses data usage`() {
        val list = AppData.listFromJson(
            """[{"package":"com.a","mobileBytes":17000000000,"mobileBackgroundBytes":5,"wifiBytes":0,"blocked":true,"protected":false}]""",
        )
        assertEquals(17_000_000_000L, list[0].mobileBytes)
        assertEquals(true, list[0].blocked)
    }

    @Test
    fun `parses dns status`() {
        val own = DnsStatus.fromJson("""{"mode":"family-filter-dns.cleanbrowsing.org","provider":null,"description":"CleanBrowsing"}""")
        assertEquals(null, own.providerId)
        val adguard = DnsStatus.fromJson("""{"mode":"dns.adguard-dns.com","provider":"adguard","description":"AdGuard"}""")
        assertEquals("adguard", adguard.providerId)
    }
}
