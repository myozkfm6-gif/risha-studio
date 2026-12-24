// بديل فاضي: قارئ الوجه يريد هالأصناف حتى يرسل إحصائيات لگوگل. ريشة ما ترسل شي، فكلها ما تسوي ولا شي.
package com.google.android.datatransport;

public abstract class Event<T> {
    public static <T> Event<T> ofData(T payload) { return new Event<T>() {}; }
}
