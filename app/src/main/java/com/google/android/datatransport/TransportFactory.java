// بديل فاضي: قارئ الوجه يريد هالأصناف حتى يرسل إحصائيات لگوگل. ريشة ما ترسل شي، فكلها ما تسوي ولا شي.
package com.google.android.datatransport;

public interface TransportFactory {
    <T> Transport<T> getTransport(String name, Class<T> type, Encoding encoding, Transformer<T, byte[]> transformer);
}
