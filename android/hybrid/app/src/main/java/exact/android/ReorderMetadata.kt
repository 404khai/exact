package exact.android

class ReorderSlotMeta(
    val rowNode: Int,
    val logicalIndex: Int,
    val key: String,
)

class ReorderListMeta(
    val node: Int,
    val listId: String,
    val group: String,
    val totalCount: Int,
    val slots: ArrayList<ReorderSlotMeta> = ArrayList(16),
)

class ReorderHandleMeta(
    val handleNode: Int,
    val rowNode: Int,
    val listNode: Int,
    val disabled: Boolean,
)
