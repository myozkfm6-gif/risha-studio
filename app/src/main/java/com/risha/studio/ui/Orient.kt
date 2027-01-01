package com.risha.studio.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.ActivityInfo
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** زر «أفقي/عرضي»: يقلب المحرك بين الوضع العرضي والوضع الطولي (أدوات يسار، لوحات يمين، خط زمني جوه). الاختيار ينحفظ. */
object Orient {
    private var value by mutableStateOf<Boolean?>(null)
    private fun prefs(c: Context) = c.getSharedPreferences("risha_orient", Context.MODE_PRIVATE)
    fun portrait(c: Context): Boolean = value ?: prefs(c).getBoolean("portrait", false).also { value = it }

    private fun activity(c: Context): Activity? = generateSequence(c) { (it as? ContextWrapper)?.baseContext }.filterIsInstance<Activity>().firstOrNull()

    fun toggle(c: Context) {
        val v = !portrait(c)
        value = v; prefs(c).edit().putBoolean("portrait", v).apply()
        activity(c)?.requestedOrientation = if (v) ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT else ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
    }

    /** اتجاه مساحة العمل حسب اختيار المستخدم. */
    fun workspace(c: Context, landscapePref: Boolean) = when {
        portrait(c) -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
        landscapePref -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
    }

    /** اسم الزر: اسم الوضع الي راح يروحله. */
    fun label(c: Context) = if (portrait(c)) "عرضي" else "أفقي"
}
