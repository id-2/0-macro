"""Offline, aggregate-only operator view. Never include any journal identifiers."""

from collections import Counter


def summary(report, policy):
    tasks = report["tasks"].values()
    states = Counter(task["state"] for task in tasks)
    submitted = sum(task["state"] == "assigned" and task["artifact"] is not None for task in tasks)
    studies = report["studies"].values()
    passed = Counter(stage for study in studies for stage in study["passed"])
    # Eligibility represents evidence only. Separate it from remaining award
    # capacity, which also depends on the next order, price and roster.
    ready = Counter()
    waiting = 0
    exhausted = 0
    for study in studies:
        if study["active"] or "scale" in study["passed"]:
            continue
        stage = study["eligible"]
        if not stage:
            waiting += 1
        elif study["spent"].get(stage, 0) >= policy["caps"][stage]:
            exhausted += 1
        else:
            ready[stage] += 1

    return {
        "running": states["assigned"] - submitted,
        "review": submitted,
        "accepted": states["accepted"],
        "rejected": states["rejected"],
        "slots": report["remaining_minutes"] // policy["review_minutes"],
        "passed": passed,
        "ready": ready,
        "waiting": waiting,
        "exhausted": exhausted,
        "net": sum(study["net"] for study in studies),
        **{name: sum(study[name] for study in studies)
           for name in ("used", "repeat", "paid", "refunds")},
    }


def count(value):
    # Only computed integers and constant labels reach the template.
    return f"{value:,d}".replace(",", "\u202f")


def row(name, value):
    return f"<li>{name}<b>{count(value)}</b></li>"


def meter(value, limit):
    return f'<progress aria-hidden="true" value="{value:d}" max="{limit:d}"></progress>'


def dashboard(report, policy):
    data = summary(report, policy)
    opened = len(report["studies"])
    slots = data["slots"]
    spent = report["spent"]
    reserved = report["reserved"]
    available = report["available"]
    paused = report["paused"]
    occupied = policy["minutes"] - report["remaining_minutes"]
    if paused:
        status = "Выдача заданий остановлена владельцем"
    elif not slots:
        status = "На новые проверки не осталось времени"
    elif not available:
        status = "Нет свободного бюджета для новых основных заданий"
    else:
        status = "Выдача заданий включена"

    stages = [("explore", "Прототип"), ("pilot", "Пилот"), ("scale", "Расширение")]
    progression = "".join(
        f"<li><span>{label}</span><b>{count(data['passed'][stage])}</b>"
        f"{meter(data['passed'][stage], max(opened, 1))}</li>" for stage, label in stages
    )
    return f"""<!doctype html>
<html lang="ru"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Rox Factory · Обзор периода</title><style>{STYLE}</style></head>
<body><header><strong>Rox Factory</strong><span>Событий в срезе · {count(report['events'])}</span></header>
<main><section class="banner"><p>Сводка за период</p><h1>{status}</h1>
<p>Агенты · {count(report['agents'])} &nbsp; / &nbsp; Назначения · {count(len(report['tasks']))}
&nbsp; / &nbsp; Идеи · {count(opened)}</p></section>
<div class="grid">
<section><h2>Бюджет в центах</h2><strong>{count(available)}</strong> свободно из {count(policy['budget'])}
{meter(spent + reserved, policy['budget'])}
<ul>{row("Потрачено", spent)}{row("В резерве", reserved)}
{row("Поступления за вычетом возвратов", data['net'] + spent)}
{row("Поступления минус возвраты и затраты", data['net'])}</ul>
<small>Резерв включает делегированную работу ровно один раз.</small></section>
<section><h2>Время владельца</h2><strong>{count(report['remaining_minutes'])}</strong>
минут свободно из {count(policy['minutes'])}
{meter(occupied, policy['minutes'])}
<ul>{row("Учтено минут", occupied)}{row("Минут на одну проверку", policy['review_minutes'])}
{row("Осталось мест для проверок", slots)}{row("Уже ждут проверки", data['review'])}</ul>
<small>Время учитывается при назначении, даже если результат отклонён.</small></section>
<section><h2>Исполнение</h2><ul>{row("В работе", data['running'])}
{row("Передано на проверку", data['review'])}{row("Принято", data['accepted'])}
{row("Отклонено", data['rejected'])}</ul><small>Включены подзадачи и повторные назначения.</small></section>
<section><h2>Принятые этапы</h2><ul class="stages">{progression}</ul>
<small>У одной идеи может быть несколько пройденных этапов. Всего идей — {count(opened)}.</small></section>
<section><h2>Подтверждения спроса</h2>
<ul>{row("Пользовались", data['used'])}{row("Вернулись", data['repeat'])}
{row("Оплатили без возврата", data['paid'])}{row("Вернули оплату", data['refunds'])}</ul>
<small>Считаются пары «идея и группа». Для пилота нужны повторные использования,
для расширения — оплаты. Минимум групп на идею — {count(policy['minimum'])}.
Расширение также ограничено остатком поступлений после затрат.</small></section>
<section><h2>Очередь по приоритету</h2><ul>
{row("К расширению", data['ready']['scale'])}{row("К пилоту", data['ready']['pilot'])}
{row("Повтор прототипа", data['ready']['explore'])}{row("Недостаточно подтверждений", data['waiting'])}
{row("Лимит этапа исчерпан", data['exhausted'])}</ul>
<small>Показаны идеи без активного задания. Для назначения нужны свободный агент,
доступное время, бюджет и разрешение владельца.</small></section>
</div></main><footer>Локальный снимок журнала. Только чтение. Денежные значения — в центах.</footer>
</body></html>"""


STYLE = """
* { box-sizing: border-box }
body { margin: auto; padding: 1.5rem; max-width: 66rem; color: #182f2d; background: #f2f5ef;
       font: 1rem/1.42 system-ui, sans-serif; font-variant-numeric: tabular-nums; overflow-wrap: anywhere }
header, li { display: flex; justify-content: space-between; gap: .6rem; align-items: baseline }
header { flex-wrap: wrap; margin-bottom: 1rem }
header strong { font-size: 1.4rem; letter-spacing: -.04em }
span, small, footer { color: #45635e }
.grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .8rem }
section { border: 1px solid #cedbd3; padding: 1.2rem; border-radius: 1rem; background: white }
.banner { background: #123e34; color: white; margin-bottom: .8rem }
.banner p { margin: 0; color: #deefcc }
h1 { font-size: clamp(1.4rem, 4vw, 2rem); margin: .24rem 0 .45rem; line-height: 1.16 }
h2 { font-size: 1.13rem; margin: 0 0 .55rem }
section strong { font-size: 1.9rem; color: #076348 }
ul { padding: 0; margin: .45rem 0 .7rem }
li { border-bottom: 1px solid #e2e9e5; padding: .35rem 0 }
b { text-align: right }
progress { width: 100%; height: .8rem; accent-color: #177555; display: block; margin-top: .5rem }
.stages li { display: grid; grid-template-columns: 1fr auto; gap: 0; border: 0 }
.stages progress { grid-column: 1 / -1; margin: .1rem 0 }
small { display: block; font-size: .87rem }
footer { margin-top: 1rem; font-size: .83rem }
@media(max-width: 44rem) {
  body { padding: .8rem }
  .grid { grid-template-columns: minmax(0, 1fr) }
  section { padding: 1rem }
}
@media print {
  @page { size: A4; margin: 10mm }
  html { font-size: 10pt }
  body { padding: 0; background: white; font-size: 10pt }
  section { padding: 8pt; break-inside: avoid }
  li { padding: 2pt 0 }
  .grid { grid-template-columns: repeat(2, minmax(0, 1fr)) }
  .banner, .banner p { color: black; background: white }
  small, footer { font-size: 9pt }
}
"""
