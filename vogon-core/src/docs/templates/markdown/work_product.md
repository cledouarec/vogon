# {{ header.name | md }}

{{ <header_fields h={header}/> }}
- **Owner**: {{ <link l={owner}/> }}

## Description

{{ description }}

## Guidance

{{ <link_list ls={guidance}/> }}

## Producers and consumers
{%- for p in processes %}

### {{ <link l={p.process}/> }}

- **Produced by**: {{ <links ls={p.producers}/> }}
- **Consumed by**: {{ <links ls={p.consumers}/> }}
{%- else %}

None.
{%- endfor %}
