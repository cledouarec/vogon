# {{ header.name | md }}

{{ <header_fields h={header}/> }}
- **Owner**: {{ <link l={owner}/> }}
{%- if extends %}
- **Extends**: {{ <link l={extends}/> }}
{%- endif %}

## Description

{{ description }}
{%- if resolved %}

## Tree

{% for item in resolved.tree %}{% if not loop.first %}
{% endif %}{{ item.indent }}- {{ <link l={item.link}/> }}{% else %}None.{% endfor %}
{%- if resolved.flow %}

## Flow

{{ resolved.flow }}

{{ resolved.flow_legend }}
{%- endif %}
{%- if resolved.matrix %}

## Responsibilities

| Task |{% for role in resolved.matrix.roles %} {{ <link l={role}/> }} |{% endfor %}
| --- |{% for role in resolved.matrix.roles %} --- |{% endfor %}
{%- for row in resolved.matrix.rows %}
| {{ <link l={row.task}/> }} |{% for letter in row.letters %} {{ letter }} |{% endfor %}
{%- endfor %}

{{ resolved.matrix.legend }}
{%- endif %}
{%- if resolved.details %}

## Details

Elements of this process that have no page of their own, or whose fields differ in this process.
{%- for detail in resolved.details %}

### <a id="{{ detail.header.id }}"></a>{{ detail.header.name | md }}

{{ <header_fields h={detail.header}/> }}
{%- if detail.level %}
- **Level**: {{ detail.level }}
{%- endif %}

{% if detail.task %}{{ <task_body b={detail.task}/> }}{% else %}{{ <activity_body b={detail.activity}/> }}{% endif %}
{%- endfor %}
{%- endif %}
{%- endif %}
