// بديل فاضي: قارئ الوجه يريد هالأصناف حتى يرسل إحصائيات لگوگل. ريشة ما ترسل شي، فكلها ما تسوي ولا شي.
package com.google.android.datatransport;

public interface Transformer<T, U> { U apply(T t); }
