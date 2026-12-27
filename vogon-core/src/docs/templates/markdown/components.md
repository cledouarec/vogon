{#- Building blocks of the pages. Whitespace convention of every template:
    tags trim the whitespace before them (`{%-`), never after, and each
    output line carries its own leading line break. -#}
{% component link(l) %}{% if l.name %}{% if l.href %}[{{ l.name | md }}]({{ l.href }}){% else %}{{ l.name | md }}{% endif %}{% if l.code %} (`{{ l.code }}`){% endif %}{% else %}`{{ l.code }}`{% endif %}{% endcomponent link %}
{% component links(ls) %}{% for l in ls %}{{ <link l={l}/> }}{% if not loop.last %}, {% endif %}{% else %}none{% endfor %}{% endcomponent links %}
{% component link_list(ls) %}{% for l in ls %}{% if not loop.first %}
{% endif %}- {{ <link l={l}/> }}{% else %}None.{% endfor %}{% endcomponent link_list %}
{% component text_list(ts) %}{% for t in ts %}{% if not loop.first %}
{% endif %}- {{ t | md }}{% else %}None.{% endfor %}{% endcomponent text_list %}
{% component header_fields(h) %}- **Kind**: {{ h.kind }}
- **Id**: `{{ h.id }}`
- **Status**: {{ h.status }}{% if h.tags %}
- **Tags**: {% for tag in h.tags %}{{ tag | md }}{% if not loop.last %}, {% endif %}{% endfor %}{% endif %}{% endcomponent header_fields %}
{% component backward(links) %}{% for b in links %}
  - {{ <link l={b.to}/> }}: {{ b.condition | md }}{% else %} none{% endfor %}{% endcomponent backward %}
{% component task_body(b) %}{{ b.heading }} Description

{{ b.description }}

{{ b.heading }} Inputs

{{ <link_list ls={b.inputs}/> }}

{{ b.heading }} Outputs

{{ <link_list ls={b.outputs}/> }}

{{ b.heading }} Entry criteria

{{ <text_list ts={b.entry_criteria}/> }}

{{ b.heading }} Exit criteria

{{ <text_list ts={b.exit_criteria}/> }}

{{ b.heading }} Flow

- **After**: {{ <links ls={b.after}/> }}
- **Feedback**:{{ <backward links={b.feedback}/> }}
- **Rework**:{{ <backward links={b.rework}/> }}

{{ b.heading }} Responsibilities

- **Responsible**: {{ <links ls={b.responsible}/> }}
- **Accountable**: {{ <link l={b.accountable}/> }}{% if b.has_support %}
- **Support**: {{ <links ls={b.support}/> }}{% endif %}
- **Consulted**: {{ <links ls={b.consulted}/> }}
- **Informed**: {{ <links ls={b.informed}/> }}

{{ b.heading }} Guidance

{{ <link_list ls={b.guidance}/> }}{% endcomponent task_body %}
{% component activity_body(b) %}{{ b.heading }} Description

{{ b.description }}

{{ b.heading }} Contains

{{ <link_list ls={b.contains}/> }}

{{ b.heading }} Flow

- **After**: {{ <links ls={b.after}/> }}{% endcomponent activity_body %}
