package io.github.ddyakovlev1.voicebridge.text

/**
 * Очистка распознанного текста простыми правилами: заминки, слова-паразиты, повторы.
 * Построчный перенос `src/cleanup.rs` программы для ПК.
 */
object Cleanup {
    /** Убираются всегда (кроме звуков-заминок, их узнаёт [isHesitation]). */
    private val ALWAYS = listOf(listOf("короче", "говоря"))

    /** Убираются только как вставные: отделены знаками препинания с обеих сторон. */
    private val PARENTHETICAL = listOf(
        listOf("это", "самое"),
        listOf("в", "общем"),
        listOf("так", "сказать"),
        listOf("как", "бы"),
        listOf("короче"),
        listOf("типа"),
        listOf("значит"),
        listOf("вот"),
        listOf("собственно"),
        listOf("блин"),
    )

    /** Перед этими словами запятая нужна и без вырезанного паразита. */
    private val COMMA_BEFORE = setOf(
        "а", "но", "что", "чтобы", "чтоб", "если", "когда", "где", "куда", "откуда",
        "как", "потому", "поэтому", "зато", "однако", "хотя", "пока",
    )

    /** Придаточное, начатое одним из этих слов, отделяется запятой. */
    private val SUBORDINATORS = setOf("когда", "если", "чтобы", "чтоб", "хотя", "пока", "поскольку")

    /** После этих слов в начале фразы запятая своя, а не из-за паразита. */
    private val INTERJECTIONS = setOf(
        "да", "нет", "привет", "хорошо", "ладно", "спасибо", "пожалуйста", "конечно",
        "слушай", "смотри", "кстати", "например",
    )

    /** Повтор этих слов осмыслен и сохраняется (список полный; плюс числа). */
    private val REPEATABLE = setOf("очень", "да", "нет", "еле", "чуть")

    private val NUMBER_WORDS = (
        "ноль нуль один одна одно два две три четыре пять шесть семь восемь " +
            "девять десять одиннадцать двенадцать тринадцать четырнадцать пятнадцать шестнадцать " +
            "семнадцать восемнадцать девятнадцать двадцать тридцать сорок пятьдесят шестьдесят " +
            "семьдесят восемьдесят девяносто сто двести триста четыреста пятьсот шестьсот семьсот " +
            "восемьсот девятьсот тысяча тысячи тысяч миллион миллиона миллионов миллиард миллиарда " +
            "миллиардов"
        ).split(' ').toSet()

    private class Token(var lead: String, var word: String, var trail: String) {
        fun copy() = Token(lead, word, trail)

        /** Слово в виде, пригодном для сравнения. */
        fun key(): String = word.lowercase().replace('ё', 'е')
        fun endsSentence() = trail.any(::isTerminator)
        fun hasBreak() = trail.any(::isBreak)
    }

    private fun isTerminator(c: Char) = c == '.' || c == '!' || c == '?' || c == '…'
    private fun isBreak(c: Char) = isTerminator(c) || c in ",:;—–()"
    private fun isPunctuation(c: Char) = isBreak(c) || c in "-\"'«»“”„[]"

    private fun tokenize(text: String): List<Token> {
        val tokens = ArrayList<Token>()
        var pendingLead = ""
        for (chunk in text.split(Regex("\\s+")).filter { it.isNotEmpty() }) {
            val body = chunk.trimStart(::isPunctuation)
            val word = body.trimEnd(::isPunctuation)
            if (word.isEmpty()) {
                // отдельно стоящий знак (тире и т. п.) прилипает к предыдущему слову
                val previous = tokens.lastOrNull()
                if (previous != null) {
                    previous.trail += " $chunk"
                } else {
                    pendingLead += "$chunk "
                }
                continue
            }
            val lead = pendingLead + chunk.substring(0, chunk.length - body.length)
            pendingLead = ""
            tokens.add(Token(lead, word, body.substring(word.length)))
        }
        return tokens
    }

    /** «э», «ээ», «эм», «мм», «а-а», «ну» и их растяжения. */
    private fun isHesitation(key: String): Boolean {
        val letters = key.filter { it != '-' }
        val first = letters.firstOrNull() ?: return false
        val run = letters.takeWhile { it == first }.length
        val rest = letters.substring(run)
        return when (first) {
            'э' -> rest.all { it == 'м' }
            'м', 'а' -> rest.isEmpty() && run >= 2
            'н' -> run == 1 && rest.isNotEmpty() && rest.all { it == 'у' }
            else -> false
        }
    }

    /** Сколько слов с начала [tokens] совпало с одним из оборотов. */
    private fun matchPhrase(tokens: List<Token>, phrases: List<List<String>>): Int? =
        phrases.firstNotNullOfOrNull { phrase ->
            val n = phrase.size
            val matches = tokens.size >= n &&
                phrase.indices.all { tokens[it].key() == phrase[it] } &&
                (0 until n - 1).all { tokens[it].trail.isEmpty() }
            if (matches) n else null
        }

    /** Начинается ли последняя часть предложения с подчинительного союза. */
    private fun inSubordinateClause(kept: List<Token>): Boolean {
        val beforeLast = maxOf(kept.size - 1, 0)
        val start = (0 until beforeLast).lastOrNull { kept[it].hasBreak() }?.let { it + 1 } ?: 0
        return kept.getOrNull(start)?.key() in SUBORDINATORS
    }

    /** Нужна ли запятая на месте вырезанного паразита. */
    private fun needsComma(kept: List<Token>, rest: List<Token>): Boolean {
        val next = rest.map { it.key() }.firstOrNull { !isHesitation(it) } ?: return false
        // после самого союза запятой не бывает: «Когда, э-э, он придёт» → «Когда он придёт»
        if (kept.lastOrNull()?.key() in SUBORDINATORS) return false
        return next in COMMA_BEFORE ||
            next.startsWith("котор") ||
            inSubordinateClause(kept) ||
            kept.lastOrNull()?.key() in INTERJECTIONS
    }

    /** Чинит знаки вокруг вырезанного: [removedTrail] — то, что стояло после него. */
    private fun repairPunctuation(kept: List<Token>, removedTrail: String, rest: List<Token>) {
        val commaNeeded = needsComma(kept, rest)
        val previous = kept.lastOrNull() ?: return
        if (previous.endsSentence()) return
        val end = removedTrail.filter(::isTerminator)
        if (end.isNotEmpty()) {
            previous.trail = trimPause(previous.trail) + end
            return
        }
        if (previous.trail.endsWith(',')) {
            if (!commaNeeded) previous.trail = previous.trail.dropLast(1)
        } else if (removedTrail.contains(',') && commaNeeded && !previous.hasBreak()) {
            previous.trail += ","
        }
    }

    /** Убирает с конца запятые, двоеточия и тире. */
    private fun trimPause(trail: String): String = trail.trimEnd(',', ':', ';', '—', '–', ' ')

    private fun capitalize(word: String): String {
        // «iPhone» и другие слова со своими заглавными не трогаем
        if (word.any(Char::isUpperCase)) return word
        val first = word.codePointAt(0)
        val size = Character.charCount(first)
        return String(Character.toChars(first)).uppercase() + word.substring(size)
    }

    private fun removeFillers(tokens: List<Token>): MutableList<Token> {
        val kept = ArrayList<Token>(tokens.size)
        // перед текущим словом по исходному тексту стоит знак или начало текста
        var opens = true
        var capitalizeNext = false
        var i = 0
        while (i < tokens.size) {
            val rest = tokens.subList(i, tokens.size)
            // одиночное «м» — тоже заминка, но после числа это метры
            val afterNumber = kept.lastOrNull()?.let { isNumber(it.key()) } ?: false
            val firstKey = rest[0].key()
            val unit = (firstKey == "м" || firstKey == "мм") && afterNumber
            val loneM = firstKey == "м" && !afterNumber
            val always: Int? = when {
                unit -> null
                loneM || isHesitation(firstKey) -> 1
                else -> matchPhrase(rest, ALWAYS)
            }
            val removed = always ?: run {
                val n = matchPhrase(rest, PARENTHETICAL) ?: return@run null
                val closes = rest[n - 1].hasBreak() || rest.size == n
                if (opens && closes) n else null
            }

            if (removed == null) {
                val token = tokens[i].copy()
                if (capitalizeNext) {
                    token.word = capitalize(token.word)
                    capitalizeNext = false
                }
                opens = token.hasBreak()
                kept.add(token)
                i += 1
                continue
            }

            val atStart = kept.lastOrNull()?.endsSentence() ?: true
            if (atStart && rest[0].word.first().isUpperCase()) capitalizeNext = true
            repairPunctuation(kept, rest[removed - 1].trail, rest.subList(removed, rest.size))
            opens = opens || rest[removed - 1].hasBreak()
            i += removed
        }
        return kept
    }

    private fun isRepeatable(key: String) = key in REPEATABLE || isNumber(key)

    /** Число цифрами или словом. */
    private fun isNumber(key: String): Boolean =
        (key.any { it in '0'..'9' } && !key.any(Char::isLetter)) || key in NUMBER_WORDS

    /** Идут ли с начала [tokens] два одинаковых оборота по [n] слов. */
    private fun isRepeat(tokens: List<Token>, from: Int, n: Int): Boolean {
        if (tokens.size - from < 2 * n) return false
        val first = tokens.subList(from, from + n)
        val second = tokens.subList(from + n, from + 2 * n)
        // между копиями допустима только заминка, но не конец предложения
        val seam = first[n - 1].trail.trim()
        return seam in setOf("", ",", "...", "…", "-", "—") &&
            first.indices.all { first[it].key() == second[it].key() } &&
            (0 until n - 1).all { first[it].trail == second[it].trail } &&
            !first.all { isRepeatable(it.key()) }
    }

    private fun collapseRepeats(tokens: MutableList<Token>): MutableList<Token> {
        var i = 0
        while (i < tokens.size) {
            val n = (3 downTo 1).firstOrNull { isRepeat(tokens, i, it) }
            if (n != null) {
                // остаётся первая копия со знаком, стоявшим после второй
                tokens[i + n - 1].trail = tokens[i + 2 * n - 1].trail
                tokens.subList(i + n, i + 2 * n).clear()
                i = maxOf(i - 2, 0)
            } else {
                i += 1
            }
        }
        return tokens
    }

    private fun render(tokens: List<Token>): String {
        tokens.lastOrNull()?.let { it.trail = trimPause(it.trail) }
        return tokens.joinToString(" ") { it.lead + it.word + it.trail }
    }

    /** Убирает заминки, слова-паразиты и повторы, чинит знаки и заглавные. */
    fun clean(raw: String): String = render(collapseRepeats(removeFillers(tokenize(raw))))

    /**
     * Текст в том виде, в каком он вставляется: с пробелом на конце, чтобы следующая
     * диктовка не прилипла к точке.
     */
    fun forInsertion(text: String): String = if (text.isEmpty()) "" else "$text "
}
