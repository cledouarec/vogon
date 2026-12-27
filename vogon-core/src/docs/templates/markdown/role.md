# {{ header.name | md }}

{{ <header_fields h={header}/> }}

## Description

{{ description }}

## Owns

{{ <link_list ls={owns}/> }}

## Responsibilities
{%- for p in processes %}

### {{ <link l={p.process}/> }}

{% for letter in p.letters %}{% if not loop.first %}
{% endif %}- **{{ letter.name }}**: {{ <links ls={letter.tasks}/> }}{% endfor %}
{%- else %}

None.
{%- endfor %}
