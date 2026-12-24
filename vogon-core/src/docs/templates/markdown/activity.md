# {{ header.name | md }}

{{ <header_fields h={header}/> }}
- **Level**: {{ level }}
- **Contained by**: {{ <links ls={placement.contained_by}/> }}
- **Processes**: {{ <links ls={placement.processes}/> }}

{{ <activity_body b={body}/> }}
